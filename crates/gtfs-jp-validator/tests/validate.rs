use chrono::NaiveDate;
use gtfs_jp_validator::{validate, Feed, Options, Report};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

fn fixture() -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/valid");
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read_to_string(e.path()).unwrap(),
            )
        })
        .collect()
}

fn opts() -> Options {
    Options {
        as_of: NaiveDate::from_ymd_opt(2026, 12, 3),
        report_missing_english: true,
    }
}

fn run(files: &BTreeMap<String, String>) -> Report {
    let feed = Feed::from_files(
        files
            .iter()
            .map(|(k, v)| (k.clone(), v.clone().into_bytes())),
    );
    validate(&feed, &opts())
}

fn run_bytes(files: Vec<(String, Vec<u8>)>) -> Report {
    validate(&Feed::from_files(files), &opts())
}

#[test]
fn valid_fixture_has_no_notices() {
    let report = run(&fixture());
    assert!(report.is_valid(), "{}", report.to_text());
    assert_eq!(report.summary.warnings, 0, "{}", report.to_text());
    assert_eq!(report.summary.infos, 0, "{}", report.to_text());
}

#[test]
fn missing_required_files() {
    let mut f = fixture();
    f.remove("translations.txt");
    f.remove("fare_attributes.txt");
    let r = run(&f);
    assert_eq!(r.count("missing_required_file"), 2);
    // translations.txt がないので読み仮名も全停留所で不足
    assert_eq!(r.count("missing_stop_name_reading"), 4);
}

#[test]
fn missing_calendar() {
    let mut f = fixture();
    f.remove("calendar.txt");
    f.remove("calendar_dates.txt");
    let r = run(&f);
    assert!(r.has("missing_calendar"));
    assert!(r.has("foreign_key_violation")); // trips.service_id
}

#[test]
fn missing_reading_and_kanji_reading() {
    let mut f = fixture();
    let t = f.get_mut("translations.txt").unwrap();
    *t = t.replace("stops,stop_name,ja-Hrkt,みなとまえ,S2,,\n", "");
    *t = t.replace("だいがくきたぐち", "大学きたぐち");
    let r = run(&f);
    assert_eq!(r.count("missing_stop_name_reading"), 1);
    assert_eq!(r.count("reading_contains_kanji"), 1);
}

#[test]
fn translation_key_rules() {
    let mut f = fixture();
    f.get_mut("translations.txt").unwrap().push_str(
        "stops,stop_name,en,X,S2,,港前\n\
         routes,route_long_name,en,Y,,,\n\
         feed_info,feed_version,en,Z,1,,\n\
         stop_times,stop_headsign,en,W,T1,,\n\
         stops,stop_name,en,V,NOPE,,\n",
    );
    let r = run(&f);
    assert!(r.has("translation_key_conflict"));
    assert!(r.has("translation_key_missing"));
    assert!(r.has("translation_key_forbidden"));
    assert!(r.has("translation_missing_sub_id"));
    assert!(r.has("translation_record_not_found"));
}

#[test]
fn legacy_jp_files_and_fields() {
    let mut f = fixture();
    f.insert(
        "office_jp.txt".into(),
        "office_id,office_name\nO1,本社営業所\n".into(),
    );
    f.insert("my_extension_jp.txt".into(), "a\n1\n".into());
    let trips = f.get_mut("trips.txt").unwrap();
    *trips = trips
        .replace("jp_pattern_id\n", "jp_pattern_id,jp_office_id,jp_custom\n")
        .replace(",P1\n", ",P1,O1,x\n")
        .replace(",P2\n", ",P2,O9,y\n");
    let r = run(&f);
    assert!(r.has("legacy_jp_file"));
    assert!(r.has("jp_suffix_file"));
    assert_eq!(r.count("jp_prefix_field"), 1); // jp_custom のみ
                                               // jp_office_id = O9 は office_jp.txt にない
    assert!(r
        .notices
        .iter()
        .any(|n| n.code == "foreign_key_violation" && n.field.as_deref() == Some("jp_office_id")));
}

#[test]
fn references_and_stop_times() {
    let mut f = fixture();
    let st = f.get_mut("stop_times.txt").unwrap();
    *st = st
        .replace("T1,07:06:00,07:06:30,S2,2,1", "T1,06:50:00,06:49:00,S9,2,1")
        .replace("T2,24:35:00,24:35:00,S1_1,3,1\n", "");
    st.push_str("T2,,,S1_1,3,1\n");
    let r = run(&f);
    assert!(r.has("foreign_key_violation")); // S9
    assert!(r.has("departure_before_arrival"));
    assert!(r.has("decreasing_stop_time"));
    assert_eq!(r.count("missing_terminal_time"), 2);
}

#[test]
fn trip_without_stop_times_and_unused_route() {
    let mut f = fixture();
    f.get_mut("trips.txt")
        .unwrap()
        .push_str("R1,WEEKDAY,T3,x,0,SH1,P1\n");
    f.get_mut("routes.txt")
        .unwrap()
        .push_str("R2,NLQ,2,,3,,,\n");
    let r = run(&f);
    assert!(r.has("trip_without_stop_times"));
    assert!(r.has("unused_route"));
}

#[test]
fn duplicate_keys() {
    let mut f = fixture();
    f.get_mut("stops.txt")
        .unwrap()
        .push_str("S2,港前,26.2201,127.6730,0,,Z1,\n");
    let r = run(&f);
    assert_eq!(r.count("duplicate_key"), 1);
}

#[test]
fn coordinates() {
    let mut f = fixture();
    let s = f.get_mut("stops.txt").unwrap();
    *s = s
        .replace("S2,港前,26.2201,127.6730", "S2,港前,127.6730,26.2201")
        .replace("S3,大学北口,26.2450,127.7660", "S3,大学北口,0,0");
    let r = run(&f);
    assert!(r.has("lat_lon_swapped"));
    assert!(r.has("zero_coordinates"));
}

#[test]
fn field_formats_and_required_values() {
    let mut f = fixture();
    *f.get_mut("agency.txt").unwrap() =
        "agency_id,agency_name,agency_url,agency_timezone,agency_lang\n\
        NLQ,ネロキ交通,example.jp,Asia/Seoul,\n"
            .into();
    let r = run(&f);
    assert!(r
        .notices
        .iter()
        .any(|n| n.code == "invalid_format" && n.field.as_deref() == Some("agency_url")));
    assert!(r.has("timezone_not_asia_tokyo"));
    assert!(r
        .notices
        .iter()
        .any(|n| n.code == "missing_required_value" && n.field.as_deref() == Some("agency_lang")));
}

#[test]
fn location_type_is_required_in_v4() {
    let mut f = fixture();
    let s = f.get_mut("stops.txt").unwrap();
    *s = s.replace(
        "S3,大学北口,26.2450,127.7660,0,",
        "S3,大学北口,26.2450,127.7660,,",
    );
    let r = run(&f);
    assert!(
        r.notices
            .iter()
            .any(|n| n.code == "missing_required_value"
                && n.field.as_deref() == Some("location_type"))
    );
}

#[test]
fn expired_feed() {
    let mut f = fixture();
    let fi = f.get_mut("feed_info.txt").unwrap();
    *fi = fi.replace("20270331", "20260930");
    let r = run(&f);
    assert!(r.has("feed_expired"));
}

#[test]
fn shift_jis_file_is_reported() {
    let mut files: Vec<(String, Vec<u8>)> = fixture()
        .into_iter()
        .map(|(k, v)| (k, v.into_bytes()))
        .collect();
    for (name, bytes) in files.iter_mut() {
        if name == "agency.txt" {
            // "交通" を Shift_JIS で
            *bytes = b"agency_id,agency_name\nNLQ,".to_vec();
            bytes.extend_from_slice(&[0x8C, 0xF0, 0x92, 0xCA]);
        }
    }
    let r = run_bytes(files);
    let n = r.notices.iter().find(|n| n.code == "invalid_utf8").unwrap();
    assert!(n.message.contains("Shift_JIS"));
}

#[test]
fn zip_with_subfolder() {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default();
        for (name, content) in fixture() {
            zip.start_file(format!("feed/{name}"), opt).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    buf.set_position(0);
    let feed = Feed::load_zip(buf).unwrap();
    let r = validate(&feed, &opts());
    assert!(r.has("files_in_subfolder"));
    assert_eq!(r.summary.errors, 0, "{}", r.to_text());
}

#[test]
fn json_output_is_parseable() {
    let mut f = fixture();
    f.remove("feed_info.txt");
    let r = run(&f);
    let v: serde_json::Value = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(v["summary"]["errors"], 1);
    assert_eq!(v["notices"][0]["code"], "missing_required_file");
}
