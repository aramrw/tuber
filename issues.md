let GLOBAL = "heap allocated string";

fn main():
	log(GLOBAL);
	let mut c = 0;
	while c < 5:
		// if you remove this variable it goes infinitely
		// if you keep it the while loop cant find it
		// after it passes five
		let _ = 0;
		c += 1;	
		log(c);

