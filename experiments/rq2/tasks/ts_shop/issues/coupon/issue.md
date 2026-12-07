Add percentage coupons.

`Cart.applyCoupon(percent: number)` stores a discount; `percent` must be an integer from 0 to 100
inclusive, otherwise it throws `Error("bad coupon")`. Applying again replaces the previous
coupon. `Cart.total()` returns the line sum minus `Math.floor(sum * percent / 100)`. Add a CLI
command `coupon <percent>` returning `"ok"`.
