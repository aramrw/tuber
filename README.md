/// paper pesudocode
fn main():
  regex = rgx!("...");
  for (i, item) in core::fs::readir().enum() :
    match regex.test(item.name) ??
      core::fs::rename(item.path, "vid {i}");
