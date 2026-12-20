//! Recommendation policy, separate from PoB's numerical results.
use super::{ResultSet, Task, Values};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Grade {
    Blocked,
    Worse,
    Trade,
    Equal,
    Better,
}
pub(super) struct Advice {
    grade: Grade,
    pub title: String,
    pub tip: String,
    score: f64,
}
impl Advice {
    pub fn good(&self) -> bool {
        self.grade == Grade::Better
    }
    pub fn bad(&self) -> bool {
        matches!(self.grade, Grade::Blocked | Grade::Worse)
    }
}
fn pct(x: f64, y: f64) -> f64 {
    if x > 0. {
        (y / x - 1.) * 100.
    } else if y > 0. {
        100.
    } else {
        0.
    }
}
fn delta(x: Option<f64>, y: Option<f64>) -> f64 {
    x.zip(y).map_or(0., |(x, y)| y - x)
}
fn deficit(b: &Values, level: u32) -> Option<String> {
    if level > 0 {
        return Some(format!("Не хватает уровней: {level}"));
    }
    for (name, need, have) in [
        ("силы", b.req_str, b.str),
        ("ловкости", b.req_dex, b.dex),
        ("интеллекта", b.req_int, b.int),
    ] {
        let gap = delta(have, need);
        if gap > 0. {
            return Some(format!("Не хватает {:.0} {name}", gap.ceil()));
        }
    }
    if let Some(sp) = b.spirit.filter(|v| *v < 0.) {
        return Some(format!("Не хватает {:.0} духа", -sp));
    }
    None
}

fn evaluate(
    t: &Task,
    r: &ResultSet,
    a: &Values,
    b: &Values,
    quality: Option<&Values>,
    rune: Option<(&Values, &str)>,
) -> Advice {
    let raw = t.raw.to_lowercase();
    let protected =
        raw.contains("rarity: unique") || raw.contains("corrupted") || raw.contains("mirrored");
    let d = pct(a.total, b.total);
    let hp = a
        .ehp
        .zip(b.ehp)
        .filter(|(x, y)| *x > 0. && *y > 0.)
        .map(|(x, y)| pct(x, y));
    let e = hp.unwrap_or(0.);
    let speed = 100. * delta(a.move_speed, b.move_speed);
    let pet = pct(a.pets, b.pets);
    let pack = pct(a.pack, b.pack);
    let spirit = delta(a.spirit, b.spirit);
    let resist = [
        ("огню", a.fire, b.fire),
        ("холоду", a.cold, b.cold),
        ("молнии", a.light, b.light),
        ("хаосу", a.chaos, b.chaos),
    ];
    let (element, loss) = resist
        .iter()
        .map(|&(s, x, y)| (s, -delta(x, y)))
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .unwrap();
    let res_gain = resist.iter().any(|&(_, x, y)| delta(x, y) >= 5.);
    let (hit, hit_change) = [
        ("физ.", a.phys, b.phys),
        ("огонь", a.firehit, b.firehit),
        ("холод", a.coldhit, b.coldhit),
        ("молния", a.lighthit, b.lighthit),
        ("хаос", a.chaoshit, b.chaoshit),
    ]
    .into_iter()
    .filter_map(|(name, x, y)| Some((name, pct(x?, y?))))
    .min_by(|x, y| x.1.total_cmp(&y.1))
    .unwrap_or(("", 0.));
    let attr_loss = [(a.str, b.str), (a.dex, b.dex), (a.int, b.int)]
        .into_iter()
        .any(|(x, y)| delta(x, y) < 0.);
    let attr_gain = [(a.str, b.str), (a.dex, b.dex), (a.int, b.int)]
        .into_iter()
        .any(|(x, y)| delta(x, y) > 0.);
    let danger = loss >= 5.
        || speed <= -4.9
        || hit_change <= -5.
        || spirit < 0.
        || pack <= -5.
        || pet <= -5.
        || b.wolves < a.wolves
        || b.cap < a.cap;
    let gain = d >= 2. || e >= 2. || speed >= 4.9 || (res_gain && e > 0.);
    let any_gain = d > 0.1
        || e > 0.1
        || pet > 0.1
        || pack > 0.1
        || speed > 0.1
        || spirit > 0.
        || res_gain
        || attr_gain
        || b.cap > a.cap;
    let score = d + e + speed * 0.4 + loss.max(0.) * (-0.4) + hit_change.min(0.) * 0.25;
    let make = |grade, title: &str, tip: String| Advice {
        grade,
        title: title.to_owned(),
        tip,
        score,
    };
    if let Some(reason) = deficit(b, r.level_gap) {
        return make(Grade::Blocked, "Пока не надевай", reason);
    }
    if hp.is_none()
        || a.total <= 0.
        || [
            a.fire, a.cold, a.light, a.chaos, b.fire, b.cold, b.light, b.chaos,
        ]
        .iter()
        .any(Option::is_none)
    {
        return make(
            Grade::Trade,
            "Проверь вручную",
            "Не хватает данных PoB для совета".into(),
        );
    }
    let fix = if b.wolves < a.wolves || b.cap < a.cap {
        Some(format!("Сохрани лимит волков ({})", a.cap))
    } else if loss >= 1. {
        Some(format!("Верни +{loss:.0}% к сопротивлению {element}"))
    } else if speed <= -1. {
        Some(format!("Верни {:.0} п.п. скорости бега", -speed))
    } else if spirit < 0. {
        Some(format!("Для призыва верни {:.0} духа", -spirit))
    } else if pack <= -5. || pet <= -5. {
        Some("Ищи бонус к урону приспешников".into())
    } else if hit_change <= -5. {
        Some(format!(
            "Предел удара ({hit}) {hit_change:+.0}%. Нужна защита"
        ))
    } else if e <= -2. {
        Some("Верни запас здоровья или щита".into())
    } else if d <= -2. {
        Some(
            if t.slot == 0 {
                "Ищи оружие с большим уроном"
            } else {
                "Не теряй урон основного умения"
            }
            .into(),
        )
    } else {
        None
    };
    let improve = || {
        if speed >= 4.9 {
            return format!("Скорость бега {speed:+.0} п.п.");
        }
        if protected {
            return "Особая вещь. Проверь эффекты вручную".to_owned();
        }
        if t.slot == 4 && !raw.contains("movement speed") {
            return "Ищи сапоги со скоростью бега".into();
        }
        if let Some((rv, label)) = rune {
            let dp = pct(b.total, rv.total);
            if dp >= 1.5 {
                return format!("{label} в свободное гнездо даст ещё {dp:+.1}% DPS");
            }
        }
        if let Some(q) = quality {
            let dp = pct(b.total, q.total);
            let eh = b.ehp.zip(q.ehp).map_or(0., |(x, y)| pct(x, y));
            if dp >= 0.5 && dp >= eh {
                return format!("Качество 20% даст ещё {dp:+.1}% DPS");
            }
            if eh >= 0.5 {
                return format!("Качество 20% даст ещё {eh:+.1}% EHP");
            }
        }
        if t.slot == 0 {
            return if b.pack > b.total * 0.45 {
                "Ищи бонус к урону приспешников"
            } else {
                "Сравни оружие с большим уроном"
            }
            .into();
        }
        if let Some((name, v)) = resist[..3]
            .iter()
            .filter_map(|&(n, _, v)| Some((n, v?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            && v < 40.
        {
            return format!("Ищи сопротивление {name} (сейчас {v:.0}%)");
        }
        if !raw.contains("maximum life") {
            return "Следующая цель: максимум здоровья".into();
        }
        "Не трать валюту без явного прироста".into()
    };
    if gain && d > -1. && e > -1. && !danger {
        let title = if attr_loss || protected {
            "Лучше · сверь условия"
        } else {
            "Стоит надеть"
        };
        return make(Grade::Better, title, fix.unwrap_or_else(improve));
    }
    // Check if inserting a basic rune into an open socket makes this item a clear upgrade.
    if !protected
        && let Some((rv, label)) = rune
        && evaluate(t, r, a, rv, None, None).good()
    {
        let rd = pct(a.total, rv.total);
        let re = a.ehp.zip(rv.ehp).map_or(0., |(x, y)| pct(x, y));
        let detail = if rd >= 2. && rd - d >= 0.5 {
            format!("{label} → DPS {rd:+.1}% к надетому")
        } else if re >= 2. {
            format!("{label} → EHP {re:+.1}% к надетому")
        } else {
            format!("{label} закрывает потерю сопротивлений")
        };
        return make(Grade::Trade, "Оставь под руну", detail);
    }
    // Check if +20% quality reverses a slight downgrade.
    if !protected
        && let Some(q) = quality
        && evaluate(t, r, a, q, None, None).good()
    {
        let qd = pct(a.total, q.total);
        let qe = a.ehp.zip(q.ehp).map_or(0., |(x, y)| pct(x, y));
        let extra = if qd >= 2. && qd - d >= 0.5 {
            Some(format!("DPS {qd:+.1}%"))
        } else if qe >= 2. && qe - e >= 0.5 {
            Some(format!("EHP {qe:+.1}%"))
        } else {
            None
        };
        if let Some(extra) = extra {
            return make(
                Grade::Trade,
                "Оставь для улучшения",
                format!("20% качества · {extra} к надетому"),
            );
        }
    }
    if !any_gain && (d <= -2. || e <= -2. || danger) {
        let tip = if protected {
            "Сверь эффекты и цену отдельно".into()
        } else if t.hover {
            "Можно продать после сверки вещи и цены".into()
        } else {
            "Не улучшай. Проверь цену для продажи".into()
        };
        return make(Grade::Worse, "Оставь текущую", tip);
    }
    if danger || d <= -1. || e <= -1. {
        return make(Grade::Trade, "Пока не меняй", fix.unwrap_or_else(improve));
    }

    make(
        Grade::Equal,
        "Без явной выгоды",
        fix.unwrap_or_else(improve),
    )
}
pub(super) fn pick(t: &Task, r: &ResultSet, selected: Option<bool>) -> Option<Advice> {
    let a = r.before.as_ref()?;
    let rune = r.rune.as_ref().zip(r.rune_label.as_deref());
    let first = evaluate(t, r, a, r.after.as_ref()?, r.quality.as_ref(), rune);
    let Some(c) = &r.second else {
        return Some(first);
    };
    let second = evaluate(t, r, a, c, None, None);
    let both_worse = first.grade == Grade::Worse && second.grade == Grade::Worse;
    let prefer_second = selected.unwrap_or_else(|| {
        second.grade > first.grade || (first.grade == second.grade && second.score > first.score)
    });
    let mut choice = if prefer_second { second } else { first };
    if choice.grade == Grade::Worse && selected.is_some() && !both_worse {
        choice.tip = "Проверь другой слот до продажи".into();
    }
    choice.title = format!(
        "{} · слот {}",
        choice.title,
        if prefer_second { 2 } else { 1 }
    );
    Some(choice)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Task, ResultSet) {
        let a = Values {
            total: 100.,
            ehp: Some(1000.),
            pack: 40.,
            pets: 40.,
            wolves: 4,
            cap: 4,
            move_speed: Some(1.),
            fire: Some(20.),
            cold: Some(30.),
            light: Some(10.),
            chaos: Some(0.),
            ..Default::default()
        };
        let task = Task {
            slot: 4,
            seq: 0,
            panel: false,
            hover: false,
            wolves: None,
            skill: String::new(),
            snapshot: "{}".into(),
            raw: "Rarity: Rare".into(),
            mods: 0,
            fallback: String::new(),
        };
        let r = ResultSet {
            base: None,
            before: Some(a.clone()),
            after: Some(a),
            second: None,
            set: Some(2),
            quality: None,
            rune: None,
            rune_label: None,
            level_gap: 0,
            error: None,
        };
        (task, r)
    }
    #[test]
    fn compares_both_rings_before_suggesting_sale() {
        let (t, mut r) = fixture();
        r.second = r.after.clone();
        r.after.as_mut().unwrap().cold = Some(3.);
        r.second.as_mut().unwrap().total = 110.;
        assert_eq!(pick(&t, &r, None).unwrap().title, "Стоит надеть · слот 2");
        assert!(
            pick(&t, &r, Some(false))
                .unwrap()
                .tip
                .contains("другой слот")
        );
    }
    #[test]
    fn rune_what_if_can_fix_resist_drop() {
        let (t, mut r) = fixture();
        r.after.as_mut().unwrap().total = 112.;
        r.after.as_mut().unwrap().cold = Some(18.);
        assert_eq!(pick(&t, &r, None).unwrap().title, "Пока не меняй");
        let mut with_rune = r.after.clone().unwrap();
        with_rune.cold = Some(30.);
        r.rune = Some(with_rune);
        r.rune_label = Some("Руна холода (+12%)".into());
        let advice = pick(&t, &r, None).unwrap();
        assert_eq!(advice.title, "Оставь под руну");
        assert!(advice.tip.contains("Руна холода"));
    }
    #[test]
    fn quality_can_reverse_a_downgrade() {
        let (mut t, mut r) = fixture();
        t.slot = 0;
        r.after.as_mut().unwrap().total = 95.4;
        assert_eq!(pick(&t, &r, None).unwrap().grade, Grade::Worse);
        r.quality = r.after.clone();
        r.quality.as_mut().unwrap().total = 103.8;
        let advice = pick(&t, &r, None).unwrap();
        assert_eq!(advice.title, "Оставь для улучшения");
        assert!(advice.tip.contains("+3.8%"));
        r.quality.as_mut().unwrap().cap = 3;
        assert_ne!(pick(&t, &r, None).unwrap().title, "Оставь для улучшения");
    }
    #[test]
    fn losing_resist_or_wolf_is_a_tradeoff() {
        let (t, mut r) = fixture();
        r.after.as_mut().unwrap().total = 130.;
        r.after.as_mut().unwrap().cold = Some(3.);
        let advice = pick(&t, &r, None).unwrap();
        assert_eq!(advice.grade, Grade::Trade);
        assert!(advice.tip.contains("+27%"));
        r.after.as_mut().unwrap().cold = Some(30.);
        r.after.as_mut().unwrap().wolves = 3;
        assert!(pick(&t, &r, None).unwrap().tip.contains("волков"));
    }
    #[test]
    fn missing_stats_and_requirements_prevent_green_verdict() {
        let (t, mut r) = fixture();
        r.after.as_mut().unwrap().total = 102.;
        assert!(pick(&t, &r, None).unwrap().good());
        r.after.as_mut().unwrap().ehp = None;
        assert_eq!(pick(&t, &r, None).unwrap().grade, Grade::Trade);
        r.after.as_mut().unwrap().ehp = Some(1000.);
        r.after.as_mut().unwrap().str = Some(14.);
        r.after.as_mut().unwrap().req_str = Some(19.);
        assert!(pick(&t, &r, None).unwrap().tip.contains("5 силы"));
        r.after.as_mut().unwrap().req_str = None;
        r.after.as_mut().unwrap().spirit = Some(-7.);
        assert!(pick(&t, &r, None).unwrap().tip.contains("7 духа"));
        r.level_gap = 3;
        assert_eq!(pick(&t, &r, None).unwrap().grade, Grade::Blocked);
    }
    #[test]
    fn small_changes_and_special_items() {
        let (mut t, mut r) = fixture();
        r.after.as_mut().unwrap().total = 101.;
        assert_eq!(pick(&t, &r, None).unwrap().grade, Grade::Equal);
        r.after.as_mut().unwrap().total = 90.;
        t.hover = true;
        assert!(pick(&t, &r, None).unwrap().tip.contains("сверки"));
        for special in ["Rarity: Unique", "Corrupted", "Mirrored"] {
            t.raw = special.into();
            assert!(pick(&t, &r, None).unwrap().tip.contains("эффекты"));
        }
    }
}
