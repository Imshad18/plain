// Built-in functions of Plain.
use crate::interp::{article, sort_values, touches, Interp, R};
use crate::parser::{suggest, BUILTINS};
use crate::value::*;
use indexmap::IndexMap;
use rand::Rng;
use std::collections::HashSet;

fn need(i: &Interp, name: &str, args: &[Value], n: usize) -> R<()> {
    if args.len() < n {
        return i.fail(format!("'{}' needs {} input(s), but got {}", name, n, args.len()));
    }
    Ok(())
}

fn num(i: &Interp, name: &str, v: &Value) -> R<f64> {
    match v.num() {
        Some(n) if !matches!(v, Value::Text(_)) || name == "number" => Ok(n),
        _ => i.fail(format!("'{}' needs a number, but got {}", name, article(v.kind()))),
    }
}

fn nums(i: &Interp, name: &str, args: &[Value]) -> R<Vec<f64>> {
    let items: Vec<Value> = if args.len() == 1 {
        match &args[0] {
            Value::List(l) => l.borrow().clone(),
            v => vec![v.clone()],
        }
    } else {
        args.to_vec()
    };
    let mut out = Vec::new();
    for v in &items {
        out.push(num(i, name, v)?);
    }
    Ok(out)
}

pub fn call_builtin(i: &mut Interp, name: &str, args: Vec<Value>) -> R<Value> {
    let a = &args;
    let v = match name {
        "length" | "count" | "size" => {
            need(i, name, a, 1)?;
            Value::Num(match &a[0] {
                Value::Text(s) => s.chars().count(),
                Value::List(l) => l.borrow().len(),
                Value::Map(m) => m.borrow().keys().filter(|k| !k.starts_with("__")).count(),
                Value::Nothing => 0,
                other => return i.fail(format!("I can't count {}", article(other.kind()))),
            } as f64)
        }
        "first" | "last" => {
            need(i, name, a, 1)?;
            match &a[0] {
                Value::List(l) => {
                    let l = l.borrow();
                    let x = if name == "first" { l.first() } else { l.last() };
                    x.cloned().unwrap_or(Value::Nothing)
                }
                Value::Text(s) => {
                    let c = if name == "first" { s.chars().next() } else { s.chars().last() };
                    c.map(|c| Value::text(c.to_string())).unwrap_or(Value::Nothing)
                }
                other => return i.fail(format!("{} has no {} item", capitalize_a(other.kind()), name)),
            }
        }
        "sum" => Value::Num(nums(i, name, a)?.iter().sum()),
        "average" => {
            let n = nums(i, name, a)?;
            if n.is_empty() {
                Value::Num(0.0)
            } else {
                Value::Num(n.iter().sum::<f64>() / n.len() as f64)
            }
        }
        "max" | "maximum" | "min" | "minimum" => {
            let n = nums(i, name, a)?;
            if n.is_empty() {
                return Ok(Value::Nothing);
            }
            let big = name.starts_with("max");
            Value::Num(n.into_iter().fold(if big { f64::MIN } else { f64::MAX }, |x, y| if big { x.max(y) } else { x.min(y) }))
        }
        "round" => {
            need(i, name, a, 1)?;
            let x = num(i, name, &a[0])?;
            let places = a.get(1).and_then(|v| v.num()).unwrap_or(0.0);
            let m = 10f64.powf(places);
            Value::Num((x * m).round() / m)
        }
        "floor" => Value::Num(num(i, name, a.first().unwrap_or(&Value::Nothing))?.floor()),
        "ceiling" => Value::Num(num(i, name, a.first().unwrap_or(&Value::Nothing))?.ceil()),
        "sqrt" => {
            let x = num(i, name, a.first().unwrap_or(&Value::Nothing))?;
            if x < 0.0 {
                return i.fail("I can't take the square root of a negative number");
            }
            Value::Num(x.sqrt())
        }
        "squared" => {
            let x = num(i, name, a.first().unwrap_or(&Value::Nothing))?;
            Value::Num(x * x)
        }
        "cube" => {
            let x = num(i, name, a.first().unwrap_or(&Value::Nothing))?;
            Value::Num(x * x * x)
        }
        "abs" => Value::Num(num(i, name, a.first().unwrap_or(&Value::Nothing))?.abs()),
        "log" => Value::Num(num(i, name, a.first().unwrap_or(&Value::Nothing))?.ln()),
        "sin" | "cos" | "tan" => {
            let x = num(i, name, a.first().unwrap_or(&Value::Nothing))?.to_radians();
            Value::Num(match name {
                "sin" => x.sin(),
                "cos" => x.cos(),
                _ => x.tan(),
            })
        }
        "atan2" | "angle" => {
            need(i, name, a, 2)?;
            if name == "angle" && a[0].is_kind("sprite") {
                let (p, q) = (&a[0], &a[1]);
                let dx = (q.getf("x") + q.getf("width") / 2.0) - (p.getf("x") + p.getf("width") / 2.0);
                let dy = (q.getf("y") + q.getf("height") / 2.0) - (p.getf("y") + p.getf("height") / 2.0);
                return Ok(Value::Num(dx.atan2(-dy).to_degrees().rem_euclid(360.0)));
            }
            Value::Num(num(i, name, &a[0])?.atan2(num(i, name, &a[1])?).to_degrees())
        }
        "power" => {
            need(i, name, a, 2)?;
            Value::Num(num(i, name, &a[0])?.powf(num(i, name, &a[1])?))
        }
        "clamp" => {
            need(i, name, a, 3)?;
            let (x, lo, hi) = (num(i, name, &a[0])?, num(i, name, &a[1])?, num(i, name, &a[2])?);
            Value::Num(x.max(lo).min(hi))
        }
        "distance" => {
            need(i, name, a, 2)?;
            let c = |v: &Value| (v.getf("x") + v.getf("width") / 2.0, v.getf("y") + v.getf("height") / 2.0);
            let (p, q) = (c(&a[0]), c(&a[1]));
            Value::Num(((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt())
        }
        "touches" => {
            need(i, name, a, 2)?;
            Value::Bool(touches(&a[0], &a[1]))
        }
        "uppercase" => Value::text(a.first().map(|v| v.to_string()).unwrap_or_default().to_uppercase()),
        "lowercase" => Value::text(a.first().map(|v| v.to_string()).unwrap_or_default().to_lowercase()),
        "trim" => Value::text(a.first().map(|v| v.to_string()).unwrap_or_default().trim().to_string()),
        "text" => Value::text(a.first().map(|v| v.to_string()).unwrap_or_default()),
        "number" => {
            need(i, name, a, 1)?;
            match a[0].num() {
                Some(n) => Value::Num(n),
                None => return i.fail(format!("I can't turn \"{}\" into a number", a[0])),
            }
        }
        "type" => Value::text(a.first().map(|v| v.kind()).unwrap_or("nothing")),
        "keys" | "values" => {
            need(i, name, a, 1)?;
            match &a[0] {
                Value::Map(m) => Value::list(
                    m.borrow()
                        .iter()
                        .filter(|(k, _)| !k.starts_with("__"))
                        .map(|(k, v)| if name == "keys" { Value::text(k.clone()) } else { v.clone() })
                        .collect(),
                ),
                other => return i.fail(format!("Only maps have {}, not {}", name, article(other.kind()))),
            }
        }
        "join" => {
            need(i, name, a, 1)?;
            let sep = a.get(1).map(|v| v.to_string()).unwrap_or_else(|| ", ".into());
            match &a[0] {
                Value::List(l) => Value::text(l.borrow().iter().map(|v| v.to_string()).collect::<Vec<_>>().join(&sep)),
                v => Value::text(v.to_string()),
            }
        }
        "split" => {
            need(i, name, a, 1)?;
            let s = a[0].to_string();
            let sep = a.get(1).map(|v| v.to_string()).unwrap_or_else(|| " ".into());
            let parts: Vec<Value> = if sep.is_empty() {
                s.chars().map(|c| Value::text(c.to_string())).collect()
            } else if sep == " " {
                s.split_whitespace().map(Value::text).collect()
            } else {
                s.split(sep.as_str()).map(Value::text).collect()
            };
            Value::list(parts)
        }
        "words" => Value::list(a.first().map(|v| v.to_string()).unwrap_or_default().split_whitespace().map(Value::text).collect()),
        "lines" => Value::list(a.first().map(|v| v.to_string()).unwrap_or_default().lines().map(Value::text).collect()),
        "characters" => Value::list(a.first().map(|v| v.to_string()).unwrap_or_default().chars().map(|c| Value::text(c.to_string())).collect()),
        "replace" => {
            need(i, name, a, 3)?;
            Value::text(a[0].to_string().replace(&a[1].to_string(), &a[2].to_string()))
        }
        "repeat_text" => {
            need(i, name, a, 2)?;
            Value::text(a[0].to_string().repeat(num(i, name, &a[1])?.max(0.0) as usize))
        }
        "contains" => {
            need(i, name, a, 2)?;
            return i.binary(crate::ast::Op::Contains, a[0].clone(), a[1].clone());
        }
        "position" | "index" => {
            need(i, name, a, 2)?;
            match &a[0] {
                Value::List(l) => l.borrow().iter().position(|x| x.equals(&a[1])).map_or(Value::Nothing, |p| Value::Num(p as f64 + 1.0)),
                Value::Text(s) => s.find(&a[1].to_string()).map_or(Value::Nothing, |p| Value::Num(s[..p].chars().count() as f64 + 1.0)),
                _ => Value::Nothing,
            }
        }
        "slice" => {
            need(i, name, a, 2)?;
            let from = num(i, name, &a[1])? as i64;
            let to = match a.get(2) {
                Some(v) => Some(num(i, name, v)? as i64),
                None => None,
            };
            let pick = |len: usize| -> (usize, usize) {
                let s = (from.max(1) - 1).min(len as i64) as usize;
                let e = to.map_or(len, |t| t.clamp(0, len as i64) as usize).max(s);
                (s, e)
            };
            match &a[0] {
                Value::List(l) => {
                    let l = l.borrow();
                    let (s, e) = pick(l.len());
                    Value::list(l[s..e].to_vec())
                }
                v => {
                    let c: Vec<char> = v.to_string().chars().collect();
                    let (s, e) = pick(c.len());
                    Value::text(c[s..e].iter().collect::<String>())
                }
            }
        }
        "range" => {
            need(i, name, a, 1)?;
            let (lo, hi) = if a.len() == 1 { (1.0, num(i, name, &a[0])?) } else { (num(i, name, &a[0])?, num(i, name, &a[1])?) };
            let mut v = Vec::new();
            let mut x = lo;
            while x <= hi && v.len() < 10_000_000 {
                v.push(Value::Num(x));
                x += 1.0;
            }
            Value::list(v)
        }
        "sorted" | "reversed" | "unique" => {
            need(i, name, a, 1)?;
            match &a[0] {
                Value::List(l) => {
                    let mut v = l.borrow().clone();
                    match name {
                        "sorted" => sort_values(&mut v, a.get(1).map(|k| k.to_string()).as_deref()),
                        "reversed" => v.reverse(),
                        _ => {
                            let mut out: Vec<Value> = Vec::new();
                            for x in v {
                                if !out.iter().any(|y| y.equals(&x)) {
                                    out.push(x);
                                }
                            }
                            v = out;
                        }
                    }
                    Value::list(v)
                }
                Value::Text(s) => match name {
                    "reversed" => Value::text(s.chars().rev().collect::<String>()),
                    "sorted" => {
                        let mut c: Vec<char> = s.chars().collect();
                        c.sort();
                        Value::text(c.into_iter().collect::<String>())
                    }
                    _ => {
                        let mut seen = HashSet::new();
                        Value::text(s.chars().filter(|c| seen.insert(*c)).collect::<String>())
                    }
                },
                other => return i.fail(format!("I can't do '{}' on {}", name, article(other.kind()))),
            }
        }
        "filter" | "keep" | "transform" | "each" | "find" | "every_item" | "any" | "all" | "reduce" | "sort_by" => {
            need(i, name, a, 2)?;
            let items = match &a[0] {
                Value::List(l) => l.borrow().clone(),
                other => return i.fail(format!("'{}' works on a list, not {}", name, article(other.kind()))),
            };
            let f = a[1].clone();
            match name {
                "filter" | "keep" => {
                    let mut out = Vec::new();
                    for x in items {
                        if i.call_value(&f, vec![x.clone()])?.truthy() {
                            out.push(x);
                        }
                    }
                    Value::list(out)
                }
                "transform" | "each" => {
                    let mut out = Vec::new();
                    for x in items {
                        out.push(i.call_value(&f, vec![x])?);
                    }
                    Value::list(out)
                }
                "find" => {
                    for x in items {
                        if i.call_value(&f, vec![x.clone()])?.truthy() {
                            return Ok(x);
                        }
                    }
                    Value::Nothing
                }
                "any" => {
                    for x in items {
                        if i.call_value(&f, vec![x])?.truthy() {
                            return Ok(Value::Bool(true));
                        }
                    }
                    Value::Bool(false)
                }
                "all" | "every_item" => {
                    for x in items {
                        if !i.call_value(&f, vec![x])?.truthy() {
                            return Ok(Value::Bool(false));
                        }
                    }
                    Value::Bool(true)
                }
                "sort_by" => {
                    let mut keyed = Vec::new();
                    for x in items {
                        let k = i.call_value(&f, vec![x.clone()])?;
                        let mut m = IndexMap::new();
                        m.insert("k".to_string(), k);
                        m.insert("v".to_string(), x);
                        keyed.push(Value::map(m));
                    }
                    sort_values(&mut keyed, Some("k"));
                    Value::list(keyed.into_iter().map(|m| m.get("v")).collect())
                }
                _ => {
                    // reduce(list, fn, start)
                    let mut acc = a.get(2).cloned().unwrap_or(Value::Num(0.0));
                    for x in items {
                        acc = i.call_value(&f, vec![acc, x])?;
                    }
                    acc
                }
            }
        }
        "copy" => a.first().map(|v| v.deep_copy()).unwrap_or(Value::Nothing),
        "json" => Value::text(to_json(a.first().unwrap_or(&Value::Nothing))),
        "from_json" => match from_json(&a.first().map(|v| v.to_string()).unwrap_or_default()) {
            Ok(v) => v,
            Err(e) => return i.fail(format!("That isn't valid JSON: {}", e)),
        },
        "exists" => Value::Bool(i.path(&a.first().map(|v| v.to_string()).unwrap_or_default()).exists()),
        "env" => std::env::var(a.first().map(|v| v.to_string()).unwrap_or_default()).map(Value::text).unwrap_or(Value::Nothing),
        "random" => {
            if a.len() >= 2 {
                let lo = num(i, name, &a[0])?;
                let hi = num(i, name, &a[1])?;
                if lo.fract() == 0.0 && hi.fract() == 0.0 {
                    Value::Num(i.rng.gen_range(lo.min(hi) as i64..=lo.max(hi) as i64) as f64)
                } else {
                    Value::Num(i.rng.gen_range(lo.min(hi)..=lo.max(hi)))
                }
            } else {
                Value::Num(i.rng.gen::<f64>())
            }
        }
        "time" => Value::Num(i.start.elapsed().as_secs_f64()),
        "now" => Value::Num(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)),
        "date" => {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            let (y, m, d) = civil_from_days(secs.div_euclid(86400));
            Value::text(format!("{:04}-{:02}-{:02}", y, m, d))
        }
        "frame_time" => Value::Num(i.game.dt as f64),
        "fps" => Value::Num(if i.game.dt > 0.0 { (1.0 / i.game.dt as f64).round() } else { 60.0 }),
        "mouse_x" => Value::Num(i.game.mouse_pos().0 as f64),
        "mouse_y" => Value::Num(i.game.mouse_pos().1 as f64),
        "window_width" => Value::Num(i.game.size().0 as f64),
        "window_height" => Value::Num(i.game.size().1 as f64),
        "fetch" | "get" => {
            need(i, name, a, 1)?;
            let url = a[0].to_string();
            let opts = a.get(1).cloned().unwrap_or(Value::Nothing);
            let method = match opts.get("method") {
                Value::Nothing => "GET".to_string(),
                m => m.to_string(),
            };
            let body = opts.get("body");
            let headers = opts.get("headers");
            return crate::web::fetch(i, &url, &method, Some(&body), Some(&headers));
        }
        "post" | "put" | "patch" => {
            need(i, name, a, 1)?;
            let url = a[0].to_string();
            let body = a.get(1).cloned().unwrap_or(Value::Nothing);
            let headers = a.get(2).cloned().unwrap_or(Value::Nothing);
            return crate::web::fetch(i, &url, name, Some(&body), Some(&headers));
        }
        "download" => {
            need(i, name, a, 2)?;
            return crate::web::download(i, &a[0].to_string(), &a[1].to_string());
        }
        "url_encode" => {
            let s = a.first().map(|v| v.to_string()).unwrap_or_default();
            let mut o = String::new();
            for b in s.bytes() {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    o.push(b as char);
                } else {
                    o.push_str(&format!("%{:02X}", b));
                }
            }
            Value::text(o)
        }
        "find_by_id" => {
            need(i, name, a, 3)?;
            let id = num(i, name, &a[2])?;
            return i.db_find(&a[0].clone(), &a[1].to_string(), id);
        }
        "sql" => {
            need(i, name, a, 2)?;
            let db = a[0].clone();
            return i.db_sql(&db, &a[1].to_string(), a.get(2));
        }
        _ => {
            let mut names: Vec<&str> = BUILTINS.to_vec();
            let user: Vec<String> = i.globals.iter().filter(|(_, v)| matches!(v, Value::Func(_))).map(|(k, _)| k.clone()).collect();
            names.extend(user.iter().map(|s| s.as_str()));
            let hint = suggest(name, &names).map(|s| format!(" Did you mean '{}'?", s)).unwrap_or_default();
            return i.fail(format!("I don't know how to '{}'. Define it first with: to {} ... end.{}", name, name, hint));
        }
    };
    Ok(v)
}

fn capitalize_a(kind: &str) -> String {
    crate::interp::capitalize(&article(kind))
}

// days since 1970-01-01 to (year, month, day)
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
