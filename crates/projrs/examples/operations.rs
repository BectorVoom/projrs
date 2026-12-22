//! Lists the operations between two CRSs.
//!
//! Usage: `operations DATABASE SOURCE TARGET`

use projrs::{Context, ProjOperation, Transformer};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let (Some(database), Some(source), Some(target)) =
        (arguments.next(), arguments.next(), arguments.next())
    else {
        return Err("usage: operations DATABASE SOURCE TARGET".into());
    };
    let context = Context::builder().database_path(database).build();
    let transformer = Transformer::new(&context, &source, &target)?;
    for operation in transformer.operations() {
        let accuracy = operation.accuracy();
        println!("{} (accuracy {accuracy:?})", operation.name());
        let definition = operation.definition().unwrap_or("no PROJ string");
        println!("  {definition}");
        if !operation.is_usable() {
            let problem = ProjOperation::with_resources(definition, &context).err();
            println!("  cannot run: {problem:?}");
        }
    }
    Ok(())
}
