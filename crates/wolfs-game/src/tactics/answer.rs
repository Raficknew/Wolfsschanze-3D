//! The decision server's answer as squad advice (port of `src/tactics/answer.ts`).

use serde_json::{Map, Value};
use wolfs_sim::sim::{ORDER_IDS, SquadAdvice};

use super::order_name;

fn is_prob(v: &Value) -> bool {
    v.as_f64().is_some_and(|n| n.is_finite() && (0.0..=1.0).contains(&n))
}

/// `answers[key].probabilities` when both are objects and every value is a probability.
fn probabilities<'a>(answers: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    let p = answers.get(key)?.as_object()?.get("probabilities")?.as_object()?;
    p.values().all(is_prob).then_some(p)
}

/// Turns the server's answer (`{ answers: { order: { probabilities }, aggression: { probabilities } } }`) into advice
/// for `squad`. None when the answer is not an object, a question or its probabilities are missing, any probability
/// (unknown keys included) is not a finite number in [0, 1], no known order is given, or aggression lacks "0", "1" or
/// "2". Unknown order keys are dropped; a missing known order is NaN in `SquadAdvice::order` (the sim counts it as 0,
/// the decision log shows it as missing). Nothing is renormalised: the sim does that.
pub fn parse_answer(json: &Value, squad: usize) -> Option<SquadAdvice> {
    let answers = json.as_object()?.get("answers")?.as_object()?;
    let order = probabilities(answers, "order")?;
    let aggr = probabilities(answers, "aggression")?;
    let mut out = [f64::NAN; 6];
    let mut any = false;
    for (i, id) in ORDER_IDS.iter().enumerate() {
        if let Some(v) = order.get(order_name(*id)) {
            out[i] = v.as_f64()?;
            any = true;
        }
    }
    if !any {
        return None;
    }
    let level = |k: &str| aggr.get(k).and_then(Value::as_f64);
    let aggression = [level("0")?, level("1")?, level("2")?];
    Some(SquadAdvice { squad, order: out, aggression: Some(aggression) })
}
