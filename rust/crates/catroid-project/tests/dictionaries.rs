use catroid_project::{parse_project, HeadlessRunner};

fn string_formula(category: &str, value: &str) -> String {
    format!("<formula category=\"{category}\"><type>STRING</type><value>{value}</value></formula>")
}

fn number_formula(category: &str, value: f64) -> String {
    format!("<formula category=\"{category}\"><type>NUMBER</type><value>{value}</value></formula>")
}

fn dictionary_function(function: &str, dictionary: &str, key: Option<&str>) -> String {
    let right = key.map(|key| format!("<rightChild><type>STRING</type><value>{key}</value></rightChild>")).unwrap_or_default();
    format!("<type>FUNCTION</type><value>{function}</value><leftChild><type>STRING</type><value>{dictionary}</value></leftChild>{right}")
}

fn assertion(actual: &str, expected: &str) -> String {
    format!("<brick type=\"AssertEqualsBrick\"><formulaList><formula category=\"ASSERT_EQUALS_ACTUAL\">{actual}</formula><formula category=\"ASSERT_EQUALS_EXPECTED\">{expected}</formula></formulaList></brick>")
}

fn dictionary_brick(kind: &str, binding: &str, formulas: &str) -> String {
    let binding = binding.strip_prefix("ref:").map_or_else(
        || format!("<userDictionary>{binding}</userDictionary>"),
        |reference| format!("<userDictionary reference=\"{reference}\"/>"),
    );
    format!("<brick type=\"{kind}\"><formulaList>{formulas}</formulaList>{binding}</brick>")
}

#[test]
fn dicionarios_preservam_escopo_e_executam_bricks_e_funcoes() {
    let first = dictionary_brick(
        "SetDictionaryValueBrick",
        "<name>save</name>",
        &(string_formula("DICTIONARY_KEY", "name") + &string_formula("DICTIONARY_VALUE", "Moon")),
    );
    let global = "ref:../../brick[1]/userDictionary";
    let local = "<name>local</name>";
    let bricks = vec![
        first,
        dictionary_brick("SetDictionaryValueBrick", global, &(string_formula("DICTIONARY_KEY", "score") + &number_formula("DICTIONARY_VALUE", 42.0))),
        assertion(&dictionary_function("DICTIONARY_VALUE", "save", Some("name")), "<type>STRING</type><value>Moon</value>"),
        assertion(&dictionary_function("DICTIONARY_CONTAINS", "save", Some("name")), "<type>NUMBER</type><value>1</value>"),
        assertion(&dictionary_function("DICTIONARY_SIZE", "save", None), "<type>NUMBER</type><value>2</value>"),
        dictionary_brick("DeleteDictionaryKeyBrick", global, &string_formula("DICTIONARY_KEY", "name")),
        assertion(&dictionary_function("DICTIONARY_VALUE", "save", Some("name")), "<type>STRING</type><value></value>"),
        assertion(&dictionary_function("DICTIONARY_CONTAINS", "save", Some("name")), "<type>NUMBER</type><value>0</value>"),
        assertion(&dictionary_function("DICTIONARY_SIZE", "save", None), "<type>NUMBER</type><value>1</value>"),
        dictionary_brick("SetDictionaryValueBrick", local, &(string_formula("DICTIONARY_KEY", "score") + &number_formula("DICTIONARY_VALUE", 7.0))),
        assertion(&dictionary_function("DICTIONARY_VALUE", "local", Some("score")), "<type>NUMBER</type><value>7</value>"),
        assertion(&dictionary_function("DICTIONARY_CONTAINS", "save", Some("local-only")), "<type>NUMBER</type><value>0</value>"),
        dictionary_brick("ClearDictionaryBrick", global, ""),
        assertion(&dictionary_function("DICTIONARY_SIZE", "save", None), "<type>NUMBER</type><value>0</value>"),
        assertion(&dictionary_function("DICTIONARY_SIZE", "local", None), "<type>NUMBER</type><value>1</value>"),
    ];
    let xml = format!(r#"<program><header><programName>dictionary test</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><programDictionaryList><userDictionary reference="../../scenes/scene/objectList/object/scriptList/script/brickList/brick[1]/userDictionary"/></programDictionaryList><scenes><scene><name>Scene</name><objectList><object name="actor"><userDictionaries><userDictionary><name>local</name></userDictionary></userDictionaries><scriptList><script type="StartScript"><brickList>{}</brickList></script></scriptList></object></objectList></scene></scenes></program>"#, bricks.join(""));
    let project = parse_project(&xml).unwrap();
    assert!(project.user_data.global_dictionaries.contains("save"));
    assert!(project.user_data.sprite_dictionaries.get(&("Scene".into(), "actor".into())).unwrap().contains("local"));
    let report = HeadlessRunner::new().run(&project, None);
    assert!(report.succeeded(), "assertions={:#?}\nerrors={:#?}\nunsupported={:#?}", report.assertions, report.errors, report.unsupported_bricks);
    assert_eq!(report.assertions.len(), 10);
    assert!(report.global_dictionaries.get("save").unwrap().is_empty());
}
