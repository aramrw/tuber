// the computer picks a "secret" number.
let secret_number = 77;

// a function to check a single guess.
// it returns true if the guess was correct, otherwise false.
fn check_guess(guess, secret): 
    if guess == secret:
        log("you guessed it! the number was {}.\n", secret);
        -> true;

    if guess < secret:
        log("guess #{}: too low!\n", guess);

    if guess > secret:
        log("guess #{}: too high!\n", guess);

    -> false;


// --- the main game logic ---
fn main():
    log("i'm thinking of a number...\n");

    // we'll simulate a player making a few guesses.
    let mut guess_count = 0;
    let mut has_won = false;

    // player's first guess
    guess_count += 1;
    has_won = check_guess(50, secret_number);
    if has_won: ->; // exit if they won

    // player's second guess
    guess_count += 1;
    has_won = check_guess(80, secret_number);
    if has_won: ->;

    // player's third guess
    guess_count += 1;
    has_won = check_guess(75, secret_number);
    if has_won: ->;
    
    // player's final, correct guess
    guess_count += 1;
    has_won = check_guess(77, secret_number);
    if has_won: ->;


// start the game by calling main.
main();
