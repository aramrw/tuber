# Debugging Log: Things that DON'T work for the 'index out of bounds' error

This document lists the hypotheses and attempted fixes that have been tried and proven incorrect. This is to avoid repeating the same debugging steps.

## Failed Hypotheses and Fixes

1.  **Hypothesis:** An extra `Opcode::Pop` is generated at the end of the `while` loop's body.
    *   **Attempt:** Removing `Opcode::Pop` from `Statement::Expression` for the last statement of a `while` loop.
    *   **Result:** This led to a "Type mismatch" error. The `Pop` is necessary for expression statements to clean up their result from the stack.

2.  **Hypothesis:** The `Statement::Assignment` is missing an `Opcode::Pop`.
    *   **Attempt:** Adding an `Opcode::Pop` after the assignment statement in `compile.rs`.
    *   **Result:** This reintroduced the original "index out of bounds" error.

3.  **Hypothesis:** The VM's `SetLocal` opcode performs a "Pop and Set", and the explicit `Opcode::Pop` in `assignment_statement` is causing a double pop.
    *   **Attempt:** Removing the `Opcode::Pop` from `assignment_statement`.
    *   **Result:** This caused a "Type mismatch" error. Analysis of the VM code for `SetLocal` shows that it performs a "Peek and Set", so the `Pop` is necessary to clean up the value from the stack after the assignment.

4.  **Hypothesis:** The `while` loop itself is leaving a value on the stack.
    *   **Attempt:** Adding an `Opcode::Pop` after the `while` loop compilation.
    *   **Result:** This did not fix the "Type mismatch" error that was present at that time.

5.  **Hypothesis:** The `let _ = 0;` statement inside the loop is the cause of the issue.
    *   **Attempt:** Removing the `let _ = 0;` line from `main.p`.
    *   **Result:** This changed the error to a "Type mismatch", but did not solve the underlying problem. The original "index out of bounds" error returned when the line was restored.

6.  **Hypothesis:** The `end_scope` call after the `while` loop body is incorrect.
    *   **Attempt:** Commenting out the `end_scope` call.
    *   **Result:** This caused a "Type mismatch" error, confirming that `end_scope` is necessary and correctly popping the local variables declared inside the loop's scope.
