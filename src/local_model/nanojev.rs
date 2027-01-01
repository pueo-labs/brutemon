//! NanoJev's single-state Choice protocol. No teacher, labels or free text generation.
use super::*;
use serde::de::{Error, MapAccess, Visitor};
use serde_json::{Value, json};

const QUESTION: &str = "Which action makes safe progress towards the stated goal?";

pub(super) fn request(record: &DecisionRecord) -> Result<(String, Vec<u8>)> {
    if !(2..=255).contains(&record.options.len()) || record.state_summary.trim().is_empty() {
        return Err("NanoJev requires state and 2 to 255 options".into());
    }
    let mut criteria = serde_json::Map::new();
    for option in &record.options {
        criteria.insert(
            format!("action_{}", option.option_index),
            Value::String(serde_json::to_string(&option.skill)?),
        );
    }
    let question = json!({"type":"choice","instructions":QUESTION,"criteria":criteria});
    let id = crate::game::sha256(&serde_json::to_vec(&(
        &record.id,
        &record.run_id,
        record.frame,
        &record.state_summary,
        &question,
    ))?);
    let body = serde_json::to_vec(&json!({"states":[{
        "id":id, "state":record.state_summary,"questions":{"action":question}
    }]}))?;
    if body.len() > 64 * 1024 {
        return Err("NanoJev request exceeds 64 KiB".into());
    }
    Ok((id, body))
}

#[derive(Deserialize)]
struct Response {
    schema_version: String,
    execution: Execution,
    states: [State; 1],
}
#[derive(Deserialize)]
struct Execution {
    network_model_calls: u64,
    autoregressive_decode_steps: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    id: String,
    answers: Answers,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answers {
    action: Answer,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    #[serde(rename = "type")]
    kind: String,
    choice: String,
    value: String,
    #[serde(deserialize_with = "distribution")]
    probabilities: Vec<f64>,
}

// Collect by numeric label, never object iteration order. Deserializing a
// generic JSON map first would silently replace duplicate probabilities.
fn distribution<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<f64>, D::Error> {
    struct Probabilities;
    impl<'de> Visitor<'de> for Probabilities {
        type Value = Vec<f64>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("one probability per action")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut values = [None; 255];
            let mut count = 0;
            while let Some((key, p)) = map.next_entry::<String, f64>()? {
                let i = key
                    .strip_prefix("action_")
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|i| *i < values.len() && key == format!("action_{i}"))
                    .ok_or_else(|| A::Error::custom("unknown action"))?;
                if !(0.0..=1.0).contains(&p) || values[i].replace(p).is_some() {
                    return Err(A::Error::custom("duplicate or invalid probability"));
                }
                count += 1;
            }
            values[..count]
                .iter()
                .copied()
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| A::Error::custom("missing action"))
        }
    }
    d.deserialize_map(Probabilities)
}

pub(super) fn parse(
    bytes: &[u8],
    id: &str,
    record: &DecisionRecord,
) -> Result<Option<ChoiceReply>> {
    Ok(
        winner(bytes, id, record.options.len())?.map(|(i, weight)| ChoiceReply {
            decision_id: record.id.clone(),
            option_index: i,
            skill: record.options[i].skill.clone(),
            rationale: format!("NanoJev ranked option {i} first with weight {weight:.4}"),
            latency_ms: 0,
        }),
    )
}

/// Validate the same typed distribution for recorded choices and live advice.
pub(super) fn winner(bytes: &[u8], id: &str, count: usize) -> Result<Option<(usize, f64)>> {
    if !(2..=255).contains(&count) || bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{')
    {
        return Err("Invalid NanoJev choice envelope".into());
    }
    let reply: Response = serde_json::from_slice(bytes)?;
    let [state] = reply.states;
    let answer = state.answers.action;
    let p = &answer.probabilities;
    if reply.schema_version != "openjev-toy-inference-v1"
        || reply.execution.network_model_calls != 0
        || reply.execution.autoregressive_decode_steps != 0
        || state.id != id
        || answer.kind != "choice"
        || answer.choice != answer.value
        || p.len() != count
        || (p.iter().sum::<f64>() - 1.).abs() > 1e-5
    {
        return Err("Unexpected NanoJev reply".into());
    }
    let i = p
        .iter()
        .enumerate()
        .find(|(i, _)| answer.choice == format!("action_{i}"))
        .map(|(i, _)| i)
        .ok_or("Unknown NanoJev choice")?;
    if p.iter().any(|v| *v > p[i]) {
        return Err("Choice contradicts distribution".into());
    }
    if p[i] <= 0.5 || p.iter().filter(|v| **v == p[i]).count() != 1 {
        return Ok(None);
    }
    Ok(Some((i, p[i])))
}

#[cfg(test)]
mod tests {
    use super::super::tests::sample_decision;
    use super::*;

    fn response(id: &str, probs: &str) -> String {
        json!({"schema_version":"openjev-toy-inference-v1","execution":{"network_model_calls":0,"autoregressive_decode_steps":0},
            "states":[{"id":id,"answers":{"action":{"type":"choice","choice":"action_1","value":"action_1","probabilities":null}}}]}).to_string().replace("null",probs)
    }

    #[test]
    fn loopback_choice_deferral_and_stale_response_share_the_script_fallback() {
        let record = sample_decision();
        let id = request(&record).unwrap().0;
        let replies = [
            response(&id, r#"{"action_0":0.2,"action_1":0.8}"#),
            response(&id, r#"{"action_0":0.5,"action_1":0.5}"#),
            response("old", r#"{"action_0":0.2,"action_1":0.8}"#),
        ]
        .map(|body| {
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .into_bytes()
        });
        let (endpoint, server) = super::super::tests::spawn_mock_http_queue(replies.into());
        let mut cfg =
            LocalModelConfig::for_live_choice(endpoint, LocalBackend::NanoJev, "synthetic".into());
        assert!(cfg.validate().is_err());
        cfg.endpoint = LocalEndpoint::parse(
            &cfg.endpoint
                .as_str()
                .replace("/api/generate", "/api/evaluate"),
        )
        .unwrap();
        let choose = || choose_skill_or_script(ModelPermission::Choose, &cfg, &record, None);
        assert_eq!(choose().resolved.chosen_option, 1);
        assert_eq!(
            choose().resolved.fallback_reason,
            Some(FallbackReason::Deferred)
        );
        assert_eq!(
            choose().resolved.fallback_reason,
            Some(FallbackReason::IllegalChoice)
        );
        server.join().unwrap();
    }

    #[test]
    fn accepts_only_matching_normalized_complete_choice() {
        let record = sample_decision();
        let (id, body) = request(&record).unwrap();
        let payload: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            payload["states"][0]["questions"]["action"]["type"],
            "choice"
        );
        assert!(!String::from_utf8(body).unwrap().contains("wins"));
        let decode = |s: &str| parse(s.as_bytes(), &id, &record);
        let valid = response(&id, r#"{"action_1":0.8,"action_0":0.2}"#);
        assert_eq!(decode(&valid).unwrap().unwrap().option_index, 1);
        assert!(
            decode(&response(&id, r#"{"action_0":0.5,"action_1":0.5}"#))
                .unwrap()
                .is_none()
        );
        for bad in [
            r#"{"action_0":0.9,"action_1":0.1}"#,
            r#"{"action_0":0.3,"action_1":0.6}"#,
            r#"{"action_1":1.0}"#,
            r#"{"action_0":0.2,"action_1":0.8,"action_1":0.8}"#,
            r#"{"action_0":0.2,"action_2":0.8}"#,
            r#"{"action_0":-0.2,"action_1":1.2}"#,
        ] {
            assert!(decode(&response(&id, bad)).is_err());
        }
        let mut changed = record.clone();
        changed.frame += 1;
        assert!(parse(valid.as_bytes(), &request(&changed).unwrap().0, &changed).is_err());
        for bad in [
            valid.replace(&id, "other"),
            valid.replace("calls\":0", "calls\":1"),
            valid.replace("openjev-toy-inference-v1", "unknown"),
        ] {
            assert!(decode(&bad).is_err());
        }
    }
}
