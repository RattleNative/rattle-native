//! A local week of study sessions for examples/charts.tsx.
rattle_native::bridge_record! {
    struct Session { id: i64, day: String, subject: String, minutes: i64 }
}

rattle_native::bridge_record! {
    struct Week { sessions: Vec<Session> }
}

rattle_native::bridge_record! {
    struct Period { days: i64 }
}

pub fn register(bridge: &mut rattle_native::Bridge) -> Result<(), &'static str> {
    bridge.register("loadStudyLog", |period: Period| {
        if !(1..=7).contains(&period.days) {
            return Err("Choose 1 to 7 days".into());
        }
        let sessions = [
            ("Mon", "Design", 45),
            ("Tue", "Rust", 75),
            ("Wed", "Databases", 30),
            ("Thu", "Rust", 90),
            ("Fri", "Design", 60),
            ("Sat", "Databases", 40),
            ("Sun", "Graphics", 80),
        ]
        .into_iter()
        .take(period.days as usize)
        .enumerate()
        .map(|(i, (day, subject, minutes))| Session {
            id: i as i64 + 1,
            day: day.into(),
            subject: subject.into(),
            minutes,
        })
        .collect();
        Ok(Week { sessions })
    })
}
