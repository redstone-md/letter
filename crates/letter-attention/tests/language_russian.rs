//! Russian: who may do something, what is over, and which day is meant.

mod language_support;

use chrono_tz::Europe::Prague;
use language_support::{deadlines, plain, read};
use letter_attention::{TextFacts, What};

fn has_loss(facts: &TextFacts) -> bool {
    facts
        .findings
        .iter()
        .any(|found| matches!(found.what, What::Loss(_)))
}

fn has(facts: &TextFacts, what: &What) -> bool {
    facts.findings.iter().any(|found| found.what == *what)
}

/// The days of the deadlines, as the reader sees them.
fn days(text: &str) -> Vec<String> {
    let facts = read(plain("Уведомление", text));
    deadlines(&facts)
        .iter()
        .filter_map(|deadline| deadline.at)
        .map(|at| at.with_timezone(&Prague).format("%m-%d").to_string())
        .collect()
}

#[test]
fn what_stops_working_is_a_loss() {
    for text in [
        "Сервер db-2 не отвечает уже десять минут.",
        "Ключ доступа перестанет действовать в январе.",
        "Письма больше приниматься не будут.",
        "Диск на сервере заполнен на 96 %.",
        "Резервная копия базы не создана.",
        "Ваш рейс 214 отменён.",
        "Мы удержим эту сумму из вашего депозита.",
        "Уязвимость уже используется злоумышленниками.",
    ] {
        let facts = read(plain("Уведомление", text));
        assert!(has_loss(&facts), "{text}: {facts:?}");
    }
}

#[test]
fn what_the_reader_may_do_or_what_is_over_is_no_loss() {
    for text in [
        "Автопродление можно отключить в личном кабинете.",
        "Просроченная задолженность: 0,00 руб.",
        "Требование об уплате задолженности считается исполненным.",
        "Сервер был заблокирован по ошибке.",
        "Ограничения с вашего сервера сняты.",
        "Штраф оплачен.",
    ] {
        let facts = read(plain("Уведомление", text));
        assert!(!has_loss(&facts), "{text}: {facts:?}");
    }
}

/// Neither a loss nor silence: the mail stays in sight.
#[test]
fn a_rule_that_is_only_recalled_stays_notable() {
    for text in [
        "При нулевом балансе услуги приостанавливаются, а через 7 дней удаляются.",
        "Первая оплата не прошла, поэтому мы списали деньги с запасной карты.",
        "Если деньги не поступят до 20 января, обратитесь в свой банк.",
    ] {
        let facts = read(plain("Уведомление", text));
        assert!(!has_loss(&facts), "{text}: {facts:?}");
        assert!(has(&facts, &What::Notable), "{text}: {facts:?}");
        assert!(days(text).is_empty(), "{text}: {facts:?}");
    }
    // The same words about something that is going to happen.
    let threat = "Баланс отрицательный, через 3 дня мы заблокируем сервер.";
    assert!(has_loss(&read(plain("Баланс", threat))));
    assert_eq!(days(threat), ["12-31"]);
}

#[test]
fn money_that_came_is_no_request() {
    let came = read(plain("Re: аренда", "Деньги пришли, спасибо."));
    assert!(!has(&came, &What::Request), "{came:?}");
    let asked = read(plain("Аренда", "Пришли деньги до пятницы."));
    assert!(has(&asked, &What::Request), "{asked:?}");
}

#[test]
fn hours_periods_and_promises_are_no_deadlines() {
    for text in [
        "Оплатите счёт. Звоните ежедневно с 8:00 до 22:00.",
        "Просим оплатить продление на 1 год.",
        "Проверьте отчёт за 2025 год.",
        "Оплатите счёт. Решение будет принято в течение 10 рабочих дней.",
        "Долг указан по состоянию на 28.12.2026.",
        "Проверьте журнал: 03:04:40 ошибка доступа.",
    ] {
        assert!(days(text).is_empty(), "{text}: {:?}", days(text));
    }
}

#[test]
fn the_day_of_a_demand_is_found() {
    for (text, day) in [
        ("Подписать до: 11.01.2027", "01-11"),
        ("Отчёт сдайте до конца года.", "12-31"),
        ("Просим в 10-дневный срок дать пояснения.", "01-07"),
        ("Крайняя дата оплаты: 05.01.2027", "01-05"),
        ("Справку ждём до 14 января, иначе дело закроем.", "01-14"),
        ("Срок устранения нарушений — 18 января 2027 года.", "01-18"),
        (
            "Необходимо пройти осмотр до 30 декабря, приём с 8:00 до 13:00.",
            "12-30",
        ),
    ] {
        assert_eq!(days(text), [day], "{text}");
    }
}

/// In Ukrainian "год" shortens the hour.
#[test]
fn a_ukrainian_hour_stays_an_hour() {
    let text =
        "Ваш сервер буде вимкнено через 5 год, якщо ви не надасте відповідь на це звернення.";
    assert_eq!(days(text), ["12-28"]);
}

#[test]
fn what_the_reader_has_to_do_is_a_demand_with_any_verb() {
    for text in [
        "Вы должны найти замену до понедельника.",
        "Вы должны прийти в понедельник.",
        "Вы должны были оплатить счёт в понедельник.",
    ] {
        let facts = read(plain("Смена", text));
        assert!(has(&facts, &What::Demand), "{text}: {facts:?}");
        assert_eq!(days(text).len(), 1, "{text}");
    }
    for text in [
        "Вы не должны ничего делать.",
        "Мы должны найти замену сами.",
        "Вам не нужно приходить в понедельник.",
        "Вам нужно было видеть этот закат!",
        "Вы должны были получить открытку.",
        "Вам нужно только отдыхать.",
    ] {
        let facts = read(plain("Смена", text));
        assert!(!has(&facts, &What::Demand), "{text}: {facts:?}");
    }
}
