use std::ffi::OsString;

use starmap::Env as _;

use super::Environment;

#[test]
fn the_struct_reads_exactly_the_variables_that_starmap_toml_declares() {
    starmap_test::check::<Environment>();
}

#[test]
fn an_empty_path_is_a_search_path_and_an_absent_one_is_none() {
    let empty = Environment::from_vars([(OsString::from("PATH"), OsString::new())]).unwrap();
    let absent = Environment::from_vars([]).unwrap();

    assert_eq!(empty.path(), Some(OsString::new().as_os_str()));
    assert_eq!(absent.path(), None);
}

#[test]
fn a_set_board_program_and_board_are_read_and_absent_ones_are_none() {
    let set = Environment::from_vars([
        (
            OsString::from("COMPLIANCE_SITE_BOARD_PROGRAM"),
            OsString::from("/opt/board/bin/board"),
        ),
        (
            OsString::from("COMPLIANCE_SITE_BOARD"),
            OsString::from("/home/someone/board"),
        ),
    ])
    .unwrap();
    let absent = Environment::from_vars([]).unwrap();

    assert_eq!(
        set.board_program(),
        Some(OsString::from("/opt/board/bin/board").as_os_str())
    );
    assert_eq!(
        set.board(),
        Some(OsString::from("/home/someone/board").as_os_str())
    );
    assert_eq!(absent.board_program(), None);
    assert_eq!(absent.board(), None);
}

#[test]
fn a_flightdeck_variable_is_not_read() {
    let environment = Environment::from_vars([(
        OsString::from("FLIGHTDECK_BOARD"),
        OsString::from("/home/someone/board"),
    )])
    .unwrap();

    assert_eq!(environment.board(), None);
}
