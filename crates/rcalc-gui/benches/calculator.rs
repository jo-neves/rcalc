//! Baseline benchmarks for the calculator hot paths: key presses and paste parsing.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use rcalc_gui::calc::{Calculator, Operator};

fn press_expression(calculator: &mut Calculator) {
    // 12.5 × 3 + 4 ÷ 2 =
    for digit in [1, 2] {
        calculator.digit(digit);
    }
    calculator.decimal();
    calculator.digit(5);
    calculator.operator(Operator::Multiply);
    calculator.digit(3);
    calculator.operator(Operator::Add);
    calculator.digit(4);
    calculator.operator(Operator::Divide);
    calculator.digit(2);
    black_box(calculator.equals());
}

fn bench_calculator(c: &mut Criterion) {
    c.bench_function("type and evaluate 12.5 × 3 + 4 ÷ 2", |b| {
        b.iter(|| {
            let mut calculator = Calculator::new();
            press_expression(&mut calculator);
            black_box(calculator.display().len())
        });
    });

    c.bench_function("single digit press", |b| {
        let mut calculator = Calculator::new();
        b.iter(|| {
            calculator.digit(black_box(7));
            calculator.all_clear();
        });
    });

    c.bench_function("paste 1,234,567.891", |b| {
        let mut calculator = Calculator::new();
        b.iter(|| calculator.paste(black_box("1,234,567.891")));
    });
}

criterion_group!(benches, bench_calculator);
criterion_main!(benches);
