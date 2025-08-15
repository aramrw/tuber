let GLOBAL = "heap allocated string";

fn main():
	log(GLOBAL);
	let mut c = 0;
	while c < 5:
		c += 1;	
		log(c);
