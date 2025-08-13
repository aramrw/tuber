// benchmark.p

let mut i = 100;
log(i); // -> 100

if 1 == 1: {
  let i = 5; // This is a brand new, *local* variable 'i'
  let j = 10;
  log(i);    // -> 5
  log(j);    // -> 10
}

log(i); // -> 100. The inner 'i' is gone. The outer 'i' is visible again.
// log(j); // This would cause an error, because 'j' only existed in the if-block.

