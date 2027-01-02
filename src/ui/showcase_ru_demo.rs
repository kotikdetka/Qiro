//! `QIRO_DEMO_LANG=ru` for the `ready-showcase` demo: the shipped Russian
//! interface and the same invented account in Russian, for the captures on
//! qirogram.com.

#[cfg(feature = "demo-capture")]
use super::app::QiroApp;
#[cfg(feature = "demo-capture")]
use gpui_kit::Context;

/// English texts of `showcase_demo.rs` and what stands in their place.
/// "Trail conditions…" keeps its length: the link's offset comes from it.
#[rustfmt::skip]
const TEXTS: &[(&str, &str)] = &[
    // People.
    ("Ben", "Илья"), ("Ito", "Седов"),
    ("Maya", "Майя"), ("Chen", "Чернова"),
    ("Dana", "Даша"), ("Weiss", "Вольная"),
    ("Priya", "Полина"), ("Nair", "Найдёнова"),
    ("Leo", "Лев"), ("Park", "Паршин"),
    ("Sam", "Саша"), ("Rivera", "Речной"),
    ("Chloe", "Катя"), ("Martin", "Мартынова"),
    ("Tom", "Тимур"), ("Alvarez", "Алиев"),
    ("Anna", "Аня"), ("Kowalski", "Ковалёва"),
    ("Mom", "Мама"),
    // Chats and their last messages.
    ("Weekend Hikers", "Поход выходного дня"),
    ("Maya Chen", "Майя Чернова"),
    ("Night Drive. You'll love this one", "Ночная дорога. Тебе понравится"),
    ("Design Club", "Клуб дизайнеров"),
    ("Friday critique moved to 3pm", "Разбор в пятницу перенесли на 15:00"),
    ("Qiro News", "Новости Qiro"),
    ("Release 0.9: audio player bar, deep links and tray controls", "Вышла новая версия: что изменилось"),
    ("Leo Park", "Лев Паршин"),
    ("Sounds great, see you there!", "Отлично, увидимся там!"),
    ("Photography Weekly", "Фото недели"),
    ("Golden hour over the dunes", "Золотой час над дюнами"),
    ("Lunch Crew", "Обед в два"),
    ("Voting closes at 1pm", "Голосуем до часу"),
    ("Book Club", "Книжный клуб"),
    ("Chapter 7 is wild, no spoilers!", "Седьмая глава огонь, без спойлеров!"),
    ("Family", "Семья"),
    ("Dinner on Sunday at 7?", "Ужин в воскресенье в семь?"),
    ("Sam Rivera", "Саша Речной"),
    ("Thanks again for the help!", "Ещё раз спасибо за помощь!"),
    ("Chloe Martin", "Катя Мартынова"),
    ("Stop, I can't breathe", "Хватит, я не могу дышать"),
    ("Rust Meetup", "Встреча Rust"),
    ("Slides are in the pinned message", "Слайды в закреплённом сообщении"),
    ("Old Project", "Старый проект"),
    ("Gym Buddies", "Спортзал"),
    ("See you at the gym", "Увидимся в зале"),
    // The hikers.
    ("Morning all! Forecast looks perfect for Saturday", "Всем доброе утро! На субботу отличный прогноз"),
    ("Finally! I'll bring the good thermos", "Наконец-то! Возьму большой термос"),
    ("Scouted the ridge last weekend. Look at this light", "Был на хребте в прошлые выходные. Какой там свет"),
    ("Ridge at golden hour", "Хребет на закате"),
    ("Okay that is unreal", "Ничего себе"),
    ("Count me in! Leaving at 6am from the north lot", "Я с вами! Выезжаем в шесть от северной парковки"),
    ("Quick update, the trailhead parking is full by seven, so let's meet at six", "К семи парковка уже полная, давайте встретимся в шесть"),
    ("Trail conditions for tomorrow https://alpinetrails.example/ridge-loop", "Прогноз для тропы на субботу: https://alpinetrails.example/ridge-loop"),
    ("Alpine Trails", "Горные тропы"),
    ("Ridge Loop: 12 km, moderate", "Кольцо по хребту: 12 км, средняя сложность"),
    ("Clear skies, light wind at the summit. Trail dry above the tree line.", "Ясно, на вершине слабый ветер. Выше леса тропа сухая."),
    ("Perfect, bookmarking it. Packing the crampons just in case", "Отлично, сохраняю. Кошки возьму на всякий случай"),
    ("See everyone at 6. Bring snacks!", "Встречаемся в шесть. Берите перекус!"),
    ("Okay that sunset is unreal", "Какой же там закат"),
    // Maya.
    ("Okay, you have to hear this one", "Ты должен это послушать"),
    ("Night Drive", "Ночная дорога"),
    ("The Midnight Owls", "Полуночные совы"),
    ("Instant favorite. Playing it on repeat", "Сразу в избранное. Слушаю по кругу"),
    ("Sunset from my balcony tonight", "Закат с моего балкона"),
    ("Wow. Where is that?", "Ого. Где это?"),
    ("Right outside the apartment, I got lucky with the clouds", "Прямо у дома, с облаками повезло"),
    ("Sent you the new mockups, tell me what you think!", "Отправила новые макеты, скажи, как тебе!"),
    // Lunch.
    ("Lunch plans for Friday? Vote below", "Где обедаем в пятницу? Голосуем"),
    ("Where should we eat lunch?", "Где обедаем?"),
    ("Sushi place", "Суши"), ("Pizza", "Пицца"), ("Tacos", "Тако"),
    ("Sushi gets my vote", "Я за суши"),
    ("Which planet is known as the Red Planet?", "Какую планету называют Красной?"),
    ("Mars", "Марс"), ("Venus", "Венера"),
    ("Mars looks red because iron oxide, or rust, coats its surface.", "Марс красный из-за оксида железа, то есть ржавчины."),
    ("Venus?! I was so sure", "Венера?! А я был уверен"),
    ("Coffee or tea after lunch?", "Кофе или чай после обеда?"),
    ("Coffee", "Кофе"), ("Tea", "Чай"),
    // The photo channel.
    ("Morning mist in the pines. Shot at f/8, 1/60s, tripod essential for the soft look.", "Утренний туман в соснах. f/8, 1/60 с, со штатива."),
    ("Last light over the ridge line. Golden hour never gets old.", "Последний свет над хребтом. Золотой час не надоедает."),
];

pub(super) fn wanted() -> bool {
    std::env::var("QIRO_DEMO_LANG").as_deref() == Ok("ru")
}

/// `json` with every known text, as a whole JSON string, in Russian.
pub(super) fn translate(json: String) -> String {
    TEXTS.iter().fold(json, |json, (en, ru)| {
        json.replace(&format!("\"{en}\""), &format!("\"{ru}\""))
    })
}

/// The interface in the Russian this build ships.
#[cfg(feature = "demo-capture")]
pub(super) fn install(cx: &mut Context<QiroApp>) {
    let choice = qiro::lang::prefs::LanguageChoice {
        pack_id: "ru".into(),
        plural_code: "ru".into(),
        name: "Russian".into(),
        native_name: "Русский".into(),
        ..Default::default()
    };
    let snapshot = qiro::lang::prefs::build_snapshot(&choice, &[], &[]);
    super::language_ui::install_pack(Some(snapshot), cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_links_offset_still_points_at_the_link() {
        let before_link = |text: &str| {
            let at = text.find("https").unwrap_or(0);
            text.get(..at).unwrap_or("").encode_utf16().count()
        };
        let (en, ru) = TEXTS
            .iter()
            .find(|(en, _)| en.starts_with("Trail conditions"))
            .copied()
            .unwrap_or_default();
        assert!(before_link(en) > 0);
        assert_eq!(before_link(en), before_link(ru));
    }

    #[test]
    fn only_whole_strings_change() {
        assert_eq!(
            translate(r#"{"a":"Tea","b":"Team"}"#.into()),
            r#"{"a":"Чай","b":"Team"}"#
        );
    }
}
