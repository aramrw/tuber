let x = 0;

loop {
    if x > 10: {
        log("It's greater!");
        break;
    } else: {
        log("It's not greater!");
    }

    x += 1;
}

log(x);
