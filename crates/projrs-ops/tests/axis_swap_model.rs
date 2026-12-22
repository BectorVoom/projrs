//! Every order of axes, compared with the table that Lean writes. See
//! `docs/design/lean/Projrs/AxisSwap.lean`.

#![allow(clippy::unwrap_used)]

use projrs_core::Coord;
use projrs_ops::{Kernel, conversion::AxisSwap};

const TABLE: &str = include_str!("../../../tests/data/models/axis_orders.txt");

fn coord(list: &str) -> Coord {
    let values: Vec<f64> = list
        .split(',')
        .map(|value| value.parse().unwrap())
        .collect();
    let [x, y, z, t] = values[..] else {
        unreachable!("four numbers in {list}");
    };
    Coord { x, y, z, t }
}

#[test]
fn all_orders_match_the_model() {
    let input = Coord::new(1.0, 2.0, 3.0, 4.0);
    let mut count = 0;
    for line in TABLE.lines().filter(|line| !line.starts_with('#')) {
        let parts: Vec<_> = line.split(' ').collect();
        let [order, forward, inverse] = parts[..] else {
            unreachable!("three columns in {line}");
        };
        let swap = AxisSwap::from_order(order).unwrap();
        assert_eq!(swap.forward(input).unwrap(), coord(forward), "{order}");
        assert_eq!(swap.inverse(input).unwrap(), coord(inverse), "{order}");
        assert_eq!(swap.inverse(coord(forward)).unwrap(), input, "{order}");
        count += 1;
    }
    // 2, 3, and 4 axes: n! orders with 2^n signs.
    assert_eq!(count, 2 * 4 + 6 * 8 + 24 * 16);
}

#[test]
fn only_these_orders_are_accepted() {
    let axes = [-4, -3, -2, -1, 1, 2, 3, 4].map(|axis: i32| axis.to_string());
    let mut lists: Vec<String> = axes.to_vec();
    let mut accepted = 0;
    for _ in 1..4 {
        lists = lists
            .iter()
            .flat_map(|list| axes.iter().map(move |axis| format!("{list},{axis}")))
            .collect();
        accepted += lists
            .iter()
            .filter(|list| AxisSwap::from_order(list).is_ok())
            .count();
    }
    assert_eq!(accepted, 2 * 4 + 6 * 8 + 24 * 16);
}
