package store_test

// checkOutside calls the language's max: another package's has no bare name here.
func checkOutside() int { return max(1, 2) }
