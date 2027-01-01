//! Optional coaching at a verified stop. The scripted route is unchanged.
//! Never open a socket without an explicit provider and local server opt-in.
use pokebrute::{
    Result,
    eval::MAX_REPLY_LATENCY_MS,
    local_model::{LocalBackend, LocalEndpoint, LocalModelConfig, request_advice},
    observation::Observation,
    skill::{self, Milestone, SkillContext},
    world_state::{
        Cursor, World,
        decisions::{Context, Decision},
    },
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Instant};

pub(crate) enum Advisor {
    Script,
    Local(LocalModelConfig),
}

impl Advisor {
    pub(crate) fn parse(options: &BTreeMap<String, String>) -> Result<Option<Self>> {
        let get = |s: &str| options.get(s).map(String::as_str);
        let choice = get("--advisor");
        if matches!(choice, None | Some("script")) {
            if ["--url", "--model", "--timeout-ms", "--allow-local-server"]
                .iter()
                .any(|k| options.contains_key(*k))
            {
                return Err(
                    "Local server options require --advisor ollama, llama-cpp or nanojev".into(),
                );
            }
            return Ok(choice.map(|_| Self::Script));
        }
        let (backend, path) = match choice {
            Some("ollama") => (LocalBackend::OllamaGenerate, "/api/generate"),
            Some("llama-cpp") => (LocalBackend::LlamaCppCompletion, "/completion"),
            Some("nanojev") => (LocalBackend::NanoJev, "/api/evaluate"),
            _ => return Err("Choose --advisor script, ollama, llama-cpp or nanojev".into()),
        };
        let endpoint = LocalEndpoint::parse(get("--url").ok_or("Missing --url")?)?;
        if endpoint.path() != path {
            return Err(format!("This advisor requires the local endpoint {path}").into());
        }
        let timeout_ms = get("--timeout-ms").map_or(Ok(MAX_REPLY_LATENCY_MS), str::parse::<u64>)?;
        if !(1..=MAX_REPLY_LATENCY_MS).contains(&timeout_ms) {
            return Err("Use --timeout-ms from 1 to 2000 for advice".into());
        }
        let config = LocalModelConfig {
            endpoint,
            backend,
            timeout_ms,
            max_response_bytes: 64 * 1024,
            model: get("--model").ok_or("Missing --model")?.to_owned(),
            user_approved_local_server: options.contains_key("--allow-local-server"),
        };
        config.validate()?;
        Ok(Some(Self::Local(config)))
    }

    /// Return advice only. Neither a successful answer nor a failure chooses
    /// the next milestone. The caller owns the already approved route.
    pub(crate) fn review(
        &self,
        mut turn: impl FnMut() -> Option<Cursor>,
        obs: &Observation,
        skills: &SkillContext,
        goal: Milestone,
        frames: u64,
    ) -> Value {
        let started = Instant::now();
        let mut report = json!({"goal":goal,"frame":obs.frame,"authorizes_input":false,
            "choice":null,"status":"unavailable"});
        let Some(cursor) = turn() else { return report };
        let Ok(world) = World::capture(cursor.clone(), obs) else {
            return report;
        };
        report["world"] = json!(world);
        let mut local = skills.clone();
        local.save_revision = Some(cursor.revision);
        let context = Context {
            cursor: &cursor,
            observation: obs,
            skills: &local,
            goal,
            remaining_frames: frames,
        };
        let Ok(decision) = Decision::capture(context) else {
            if turn().as_ref() == Some(&cursor) {
                report["status"] = json!("no_verified_choice");
            } else {
                report["status"] = json!("stale");
                report["world"] = Value::Null;
            }
            return report;
        };
        let offered = skill::available_skills_with(obs, &local, Some(goal));
        let script = skill::choose_skill_with(goal, obs, &local, &offered).and_then(|chosen| {
            offered.iter().position(|o| {
                o.skill == chosen.skill
                    && o.targets == chosen.targets
                    && o.cost.frames_estimate.is_none_or(|cost| cost <= frames)
            })
        });
        report["options"] = json!(decision.options());
        let (status, choice) = match self {
            Self::Script => ("script", script),
            Self::Local(config) => {
                let reply = request_advice(config, &decision);
                match reply {
                    Ok(Some(bytes)) => match decision.validate(context, &bytes) {
                        Ok(suggestion) => ("suggested", Some(suggestion.option_index)),
                        Err(_) => ("rejected", script),
                    },
                    Ok(None) => ("deferred", script),
                    Err(_) if started.elapsed().as_millis() >= config.timeout_ms.into() => {
                        ("timeout", script)
                    }
                    Err(_) => ("failed", script),
                }
            }
        };
        if turn().as_ref() != Some(&cursor) {
            report["status"] = json!("stale");
            report["world"] = Value::Null;
            report["options"] = Value::Null;
            return report;
        }
        report["script_option"] = json!(script);
        report["choice"] = json!(choice);
        report["status"] = json!(status);
        report["elapsed_ms"] = json!(started.elapsed().as_millis());
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[(&str, &str)]) -> BTreeMap<String, String> {
        args.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn an_episode_has_no_model_by_default_and_advice_needs_separate_consent() {
        assert!(Advisor::parse(&options(&[])).unwrap().is_none());
        assert!(matches!(
            Advisor::parse(&options(&[("--advisor", "script")])).unwrap(),
            Some(Advisor::Script)
        ));
        for (provider, path) in [
            ("ollama", "/api/generate"),
            ("nanojev", "/api/evaluate"),
            ("llama-cpp", "/completion"),
        ] {
            let mut args = options(&[
                ("--advisor", provider),
                ("--model", "offline"),
                ("--url", &format!("http://127.0.0.1:9999{path}")),
            ]);
            assert!(Advisor::parse(&args).is_err());
            args.insert("--allow-local-server".into(), String::new());
            assert!(matches!(
                Advisor::parse(&args).unwrap(),
                Some(Advisor::Local(_))
            ));
            for (key, value) in [
                ("--advisor", "script"),
                ("--advisor", "remote"),
                ("--url", "http://127.0.0.1:11/admin"),
                ("--url", "https://example.org/api/generate"),
                ("--timeout-ms", "0"),
                ("--timeout-ms", "2001"),
            ] {
                let mut bad = args.clone();
                bad.insert(key.into(), value.into());
                assert!(Advisor::parse(&bad).is_err(), "{key}");
            }
            args.remove("--advisor");
            assert!(Advisor::parse(&args).is_err());
        }
    }
}
