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

