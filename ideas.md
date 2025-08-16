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
// thiserror translated  
core::terror;
enum ares<t>:
  <t> ok
  <dyn error> e

#[dv(terror)]
enum math_error:
  #[e("can't div {x} by 0")]
  by_zero(x),
```
```rust
ares<usize> fn divide(x, by):
  if by == 0: -> e(by_zero);
  else -> x / by;

fn main(): ares<!>
  let by = 0;
  ares<usize> divide(5, by)?;
  // [main.p<7>] "can't div {x} by 0"
ok(!);
```
