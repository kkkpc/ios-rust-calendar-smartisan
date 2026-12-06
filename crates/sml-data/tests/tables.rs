use sml_data::{pack, Format, Table, HEADER_LEN};
const HOLIDAYS: &str = include_str!("../../sml-holiday/data/holidays.csv");
#[test]
fn every_row_survives_static_container() {
    let tables: [(&str, &[u8]); 1] = [
        (HOLIDAYS, &pack::<{HEADER_LEN+HOLIDAYS.len()}>(Format::Csv, HOLIDAYS)),
    ];
    for (original, bytes) in tables {
        let table = Table::open(bytes).unwrap(); assert_eq!(table.format, Format::Csv);
        assert_eq!(table.payload.lines().collect::<Vec<_>>(), original.lines().collect::<Vec<_>>());
        println!("container rows matched: {}", original.lines().count());
    }
}
