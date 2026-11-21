use gecode_iris::build::{
    BuildError, D1, Field, Int, Num, Number, Numbers, SpecBuilder, Str, lit, num, pattern, untyped,
};
use gecode_iris::{Params, Spec};

/// An OR-Library bin packing reader. A file holds several problems, and each
/// is an instance named by its identifier, such as `u120_00`.
pub struct Binpack {
    pub spec: Spec,
    pub name: Field<Str>,
    pub capacity: Field<Num>,
    pub n_items: Field<Int>,
    pub best_bins: Field<Int>,
    pub size: Field<Num, D1>,
}

pub fn binpack() -> Result<Binpack, BuildError> {
    let mut b = SpecBuilder::new("binpack");
    let problems = b.capture("problems", 1..);
    b.line(pattern!("{problems}"));
    let (name, capacity, n_items, best_bins, size) = b.instances(|i| {
        let name = i.capture("name", untyped());
        i.line(pattern!("{name}"));
        // The triplet files write the capacity and the sizes with one decimal,
        // so both are num: int in the uniform files and float in the triplet
        // files.
        let capacity = i.capture("capacity", num());
        let n_items = i.capture("n_items", 1..);
        let best_bins = i.capture("best_bins", lit(1)..=n_items.ex());
        i.line(pattern!("{capacity} {n_items} {best_bins}"));
        let size = i.repeat(n_items, |item| {
            let size = item.capture("size", num());
            item.line(pattern!("{size}"));
            item.check(size.gt(0) & size.le(capacity))
                .message("an item must be larger than 0 and fit in a bin");
            size
        });
        (name, capacity, n_items, best_bins, size)
    });
    Ok(Binpack {
        spec: b.build()?,
        name,
        capacity,
        n_items,
        best_bins,
        size,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let binpack = binpack()?;
    let mut by_name = Params::new();
    by_name.set("instance", "u8_01");
    for (case, params) in [("uniform-by-name", by_name), ("triplets", Params::new())] {
        let path = format!("formats/binpack/cases/{case}/input.txt");
        let data = binpack.spec.read_path(&path, &params)?;
        let name: &str = data.get(binpack.name);
        let items: i64 = data.get(binpack.n_items);
        let best_bins: i64 = data.get(binpack.best_bins);
        println!("{name}: {items} items");
        // A num is an int or a float, as the file decides.
        let capacity = match data.get(binpack.capacity) {
            Number::Int(capacity) => capacity.to_string(),
            Number::Float(capacity) => format!("{capacity:?}"),
        };
        println!("  capacity {capacity}, at best {best_bins} bins");
        match data.get(binpack.size) {
            Numbers::Ints(sizes) => println!("  sizes {sizes:?}"),
            Numbers::Floats(sizes) => println!("  sizes {sizes:?}"),
        }
    }
    Ok(())
}
