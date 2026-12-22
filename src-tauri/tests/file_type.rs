//! Mac 的 `Info.plist` 為了指定 `.tndb` 的圖示，把 Tauri 會自動產生的檔案類型整份寫了一次。
//! 這裡確認它和 `tauri.conf.json` 一致，改了一邊而忘了另一邊時測試會失敗。

use plist::{Dictionary, Value};

fn info_plist() -> Dictionary {
    plist::from_bytes(include_bytes!("../Info.plist")).unwrap()
}

fn association() -> serde_json::Value {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let all = config["bundle"]["fileAssociations"].as_array().unwrap();
    assert_eq!(all.len(), 1, "Info.plist 只寫了一種檔案類型");
    all[0].clone()
}

fn only<'a>(plist: &'a Dictionary, key: &str) -> &'a Dictionary {
    let all = plist[key].as_array().unwrap();
    assert_eq!(all.len(), 1);
    all[0].as_dictionary().unwrap()
}

/// 把 JSON 的字串或字串陣列換成 plist 的值，方便比較
fn value(json: &serde_json::Value) -> Value {
    match json {
        serde_json::Value::Array(items) => Value::Array(items.iter().map(value).collect()),
        other => Value::String(other.as_str().unwrap().to_owned()),
    }
}

#[test]
fn the_mac_file_type_matches_the_config() {
    let plist = info_plist();
    let config = association();
    let exported = &config["exportedType"];

    let document = only(&plist, "CFBundleDocumentTypes");
    assert_eq!(document["CFBundleTypeName"], value(&config["name"]));
    assert_eq!(document["CFBundleTypeRole"], value(&config["role"]));
    assert_eq!(document["LSHandlerRank"], value(&config["rank"]));
    assert_eq!(document["CFBundleTypeExtensions"], value(&config["ext"]));
    assert_eq!(
        document["LSItemContentTypes"],
        Value::Array(vec![value(&exported["identifier"])])
    );

    let declared = only(&plist, "UTExportedTypeDeclarations");
    assert_eq!(declared["UTTypeIdentifier"], value(&exported["identifier"]));
    assert_eq!(declared["UTTypeDescription"], value(&config["description"]));
    assert_eq!(declared["UTTypeConformsTo"], value(&exported["conformsTo"]));
    let tags = declared["UTTypeTagSpecification"].as_dictionary().unwrap();
    assert_eq!(tags["public.filename-extension"], value(&config["ext"]));
    assert_eq!(tags["public.mime-type"], value(&config["mimeType"]));
}

#[test]
fn the_mac_file_icon_is_bundled() {
    let plist = info_plist();
    let icon = only(&plist, "CFBundleDocumentTypes")["CFBundleTypeIconFile"].clone();
    assert_eq!(
        only(&plist, "UTExportedTypeDeclarations")["UTTypeIconFile"],
        icon
    );

    // Tauri 把 bundle.icon 裡的 .icns 用原本的檔名放進程式
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let bundled = config["bundle"]["icon"].as_array().unwrap().iter();
    let expected = format!("icons/{}", icon.as_string().unwrap());
    assert!(bundled.clone().any(|path| path == expected.as_str()));
}
