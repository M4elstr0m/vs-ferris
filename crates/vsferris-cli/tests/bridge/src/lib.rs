//! Uses `otherlib`, a C# mod, through the bindings generated from its DLL.

use std::cell::Cell;
use std::rc::Rc;

use vsferris::mods::otherlib::{Button, NumberBox, Race, Races};
use vsferris::mods::rockpool::vs_ferris::rockpool::RockpoolApi;
use vsferris::prelude::*;
use vsferris::rt::NativeBuffer;

fn check(name: &str, passed: bool) {
    if passed {
        info!("BRIDGE ok: {name}");
    } else {
        error!("BRIDGE FAIL: {name}");
    }
}

#[derive(Default)]
struct Crab;

#[vsferris::class(Race)]
impl Crab {
    fn strength(&self, level: i32) -> i32 {
        level * 7
    }
}

#[derive(Default)]
struct Loud {
    presses: Cell<i32>,
}

#[vsferris::class(Button)]
impl Loud {
    fn press(&self, this: &Button, times: i32) {
        self.presses.set(self.presses.get() + times);
        this.base().press(times * 10);
    }
}

#[derive(Default)]
struct Bridge;

#[vsferris::class(ModSystem)]
impl Bridge {
    fn start_server_side(&self, _api: ServerApi) {
        RockpoolApi::empty_the_pool();
        check(
            "a rust mod calls what another exports",
            RockpoolApi::add_crab("Ferris") == 1 && RockpoolApi::crab_names() == ["Ferris"],
        );
        check(
            "and is told of its errors",
            try_call(RockpoolApi::sink).is_err(),
        );
        let seen = Rc::new(Cell::new(false));
        let heard = seen.clone();
        Races::on_registered(move |race| heard.set(race.is_some()));
        Races::register(&Crab.instantiate("crab".to_owned()));
        check(
            "a rust class derives from the other mod's",
            Races::describe_all() == "crab of strength 14",
        );
        check("the other mod's event reaches rust", seen.get());

        let mut filled = [0.0_f32; 4];
        Races::fill(&mut filled);
        check(
            "an array the other mod fills",
            filled == [0.0, 2.0, 4.0, 6.0],
        );
        let untouched = vec![1.0_f32; 3];
        Races::fill(&untouched);
        check("a shared array stays", untouched == [1.0; 3]);
        check("a read-only span", Races::sum(&[1.5, 2.5]) == 4.0);
        let mut signs = vec![3, -4];
        Races::negate(&mut signs);
        check("a writable span", signs == [-3, 4]);

        let counter = NativeBuffer::from_slice(&[40_i32]);
        let labels = ["shell", "claw"];
        check(
            "a generic method taking a pointer",
            Races::tally(&labels[..], counter.ptr()) == 42 && counter.to_vec() == [42],
        );

        let pressed = Rc::new(Cell::new(0));
        let count = pressed.clone();
        let button = Loud::default().instantiate(move |times| count.set(times));
        button.press(3);
        check("a base constructor taking a callback", pressed.get() == 30);
        check(
            "the override ran too",
            button
                .rust_state::<Loud>()
                .is_some_and(|loud| loud.presses.get() == 3),
        );

        let numbers = NumberBox::new();
        numbers.set_value(42);
        check(
            "members of a generic base class",
            numbers.value() == 42 && numbers.take() == 42,
        );
    }
}
