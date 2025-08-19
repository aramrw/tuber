use core::ffi::bindings::image;
use core::path;

fn compress_imgs(paths: [path; 5]): res<null>
	task compress = async |p: path|: 
		// .. pretend compress n return
		let img = image::image_reader::open(p)?;	
		-> img;

	let handles = 
		for path in paths:
			// runs async task in bg 
			compress(path).detach();

	// .. do more work
	
	// ensure 
	handles.join()?;
	// then return
	->;

___________________________________________________

```rust
// thiserror from rust
#[dv(display)]
enum anyresult<T>:
  ok: T,
  error: dyn error,

#[dv(terror)]
enum math_error:
  #[e("can't div {x} by 0")]
  by_zero(x),
```
```rust
anyresult<usize> fn divide(x, by):
  if by == 0: -> e(math_error::by_zero);
  else -> x / by;

anyresult<!> fn main(): 
  let by = 0;
  // [main.p<7>] "[panic] can't div {x} by 0"
  anyresult<usize> divide(5, by)?;
```

match theory
```rust
num fn main()
    let mut said_yes = false;

    while: !said_yes:
        str res = core::fs::rl()!; 

        match res ? 
            "yes": 
                log("said 'yes' ..");
                said_yes = !said_yes
            "no": 
                log("try again..");
            _: 
            log("just say yes ..");

-> 0;
```

enums
```rust
enum food:
	apple,
	pear,

fn main():
	let item = ::apple;	
	let maybe = true;

	maybe ? log("said yes") 
	_: log("said no")

	item ? 
		::apple () log("apple");
		::pear () log("pear");
	_: log("said no")

	// or
	match item ?
		apple:
		pear: 
	_ => 
```
