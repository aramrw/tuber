# log function has weird issues:

log function will print "<fn main>" here;

```paper
fn main():
	// adding comments or spaces here doesnt help
	the tokens all get ignoreda nd for some reason the main fn gets passed to log
	log("hello");
```

log function will correctly print "hello" here
for some reason the variable in between fixes the logging statement

```paper
fn main():
	let x = 0;
	log("hello");
```

i have no clue whats going on here. 
this was a frequent bug tho when it came to functions printing
all roads lead to the function implementation in paper being very
smelly and bad and not properly implemented

```paper
fn main():
	let x = 0;
	log("{}", x);

_____________

Error: paper::compiler::error

  × Cannot find value 'x' in this scope.
   ╭─[main.p:3:12]
 2 │     let x = 0;
 3 │     log("{}", x);
   ·               ┬
   ·               ╰── not in scope
   ╰────
```
