let mut count = 0;

while count < 1000000: 
    //log("{} ", count);
    count += 1;

let mut state = false;
if state == false:
	state = true;	
if state:
	log("state is set to true, setting to false");
	state = !state;

log("\nstate should be false: {}", state);
