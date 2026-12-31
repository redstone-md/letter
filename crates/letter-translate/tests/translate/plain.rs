use letter_translate::PlainText;

const MAIL: &str = "Dobrý den,\n\n\
    posíláme vám fakturu za prosinec a prosíme o její zaplacení včas,\n\
    protože jinak musíme objednávku zrušit.\n\n\
    - první položka\n\
    - druhá položka\n\n\
    S pozdravem\n\
    Jana\n\n\
    > Kdy to bude?\n";

#[test]
fn wrapped_lines_are_joined_and_all_signs_stay() {
    let plain = PlainText::new(MAIL);
    let pieces: Vec<_> = plain.paragraphs().into_iter().map(|it| it.text).collect();
    assert_eq!(
        pieces,
        [
            "Dobrý den,",
            "posíláme vám fakturu za prosinec a prosíme o její zaplacení včas, \
             protože jinak musíme objednávku zrušit.",
            "první položka",
            "druhá položka",
            "S pozdravem",
            "Jana",
            "Kdy to bude?",
        ]
    );

    let numbers: Vec<_> = (0..pieces.len())
        .map(|it| Some(format!("<{it}>")))
        .collect();
    let put = plain.put(&numbers);
    assert_eq!(
        put.text,
        "<0>\n\n<1>\n\n- <2>\n- <3>\n\n<4>\n<5>\n\n> <6>\n"
    );
    let quote = MAIL.find('>').expect("the quotation");
    assert_eq!(&put.text[put.place(quote)..], "> <6>\n");
    assert_eq!(put.place(MAIL.len()), put.text.len());
}
