use gecode_iris::build::{
    BuildError, D1, ExprExt, Field, Int, SpecBuilder, Str, decimal, lit, over, pattern, range, sum,
    ty, word,
};
use gecode_iris::{Failure, InstanceKey, Params, ReadOptions, Selector, Spec, display_path};
use std::{error::Error, fs};

/// A bin packing reader and the entries a packer needs. Capacities and sizes
/// are decimals with one place, read as whole tenths.
pub struct Binpack {
    pub spec: Spec,
    pub name: Field<Str>,
    pub capacity: Field<Int>,
    pub best_bins: Field<Int>,
    pub sizes: Field<Int, D1>,
}

/// Reads the OR-Library bin packing files: a count of problems, then for each
/// a name line, a line with the capacity, the number of items and the best
/// known number of bins, and one item size per line. Each problem is an
/// instance named by its name.
pub fn binpack() -> Result<Binpack, BuildError> {
    let b = SpecBuilder::new();
    let count = b.define_type("Count", |r| r.read(range(lit(1)..)));
    let tenths = b.define_type("Tenths", |r| r.read(decimal(1).gt(0)));
    let problems = b.field("problems").line().read(ty(&count));
    let (name, capacity, best_bins, sizes) = b.instances(|i| {
        i.count(problems);
        let name = i.field("name").line().read(word());
        let capacity = i.capture("capacity", ty(&tenths).scalar());
        let n = i.capture("n", ty(&count).scalar());
        let best_bins = i.capture("best_bins", ty(&count).scalar());
        i.line(pattern!("{capacity} {n} {best_bins}"));
        i.check(best_bins.le(n), "more bins than items");
        let sizes = i.field("sizes").each(n).line().read(ty(&tenths));
        i.check(over(sizes).all(|s| s.le(capacity)), "item does not fit");
        i.check(
            sum(sizes).le(best_bins * capacity),
            "too much for the stated bins",
        );
        i.key(name);
        (name, capacity, best_bins, sizes)
    });
    Ok(Binpack {
        spec: b.build()?,
        name,
        capacity,
        best_bins,
        sizes,
    })
}

/// A number of tenths as a decimal.
fn tenths(units: i64) -> String {
    format!("{}.{}", units / 10, units % 10)
}

/// Selects the problem named `key`.
fn named(key: &str) -> Selector {
    Selector::Key(InstanceKey::String(key.into()))
}

fn main() -> Result<(), Box<dyn Error>> {
    let binpack = binpack()?;
    let (params, options) = (Params::new(), ReadOptions::default());

    let path = "formats/binpack/cases/uniform-by-name/input.txt";
    let input = fs::read(path)?;
    let second = binpack
        .spec
        .read_instance(&input, path, &params, &named("u8_01"), &options)?;
    let triplets = binpack
        .spec
        .read_path("formats/binpack/cases/triplets/input.txt", &params)?;
    for data in [second, triplets] {
        let sizes: Vec<String> = data.get(binpack.sizes).iter().map(tenths).collect();
        println!("{}: {} items", data.get(binpack.name), sizes.len());
        let capacity = tenths(data.get(binpack.capacity));
        let bins = data.get(binpack.best_bins);
        println!("  capacity {capacity}, at best {bins} bins");
        println!("  sizes [{}]", sizes.join(", "));
    }

    // A catalog keys every problem and rejects the ones that fail a check.
    let path = "formats/binpack/cases/catalog/input.txt";
    for entry in binpack.spec.catalog_path(path, &params)?.entries() {
        let Some(InstanceKey::String(name)) = entry.key() else {
            return Err("every problem has a name".into());
        };
        match entry.rejection() {
            Some(error) => println!("{name}: rejected, {}", error.code.as_str()),
            None => println!("{name}: accepted"),
        }
    }

    let input = fs::read(path)?;
    let Err(Failure::Language(error)) =
        binpack
            .spec
            .read_instance(&input, path, &params, &named("u5_01"), &options)
    else {
        return Err("an item larger than the bin must fail".into());
    };
    println!("\n{error}");
    let path = display_path(error.path().unwrap_or_default());
    println!("code {}, path {path}", error.code.as_str());
    Ok(())
}
