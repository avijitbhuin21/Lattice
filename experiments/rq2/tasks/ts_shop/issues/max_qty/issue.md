Cap per-item quantity.

A single cart line may hold at most 99 units. Adding an item so that its line would exceed 99
throws `Error("qty limit exceeded")` and leaves the line unchanged. Existing validation (positive
integer quantity) still applies first.
