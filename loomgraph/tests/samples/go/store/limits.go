package store

var (
	retries = 2
	Names   []string
)

const Low, High = 1, 9

var max = func(a, b int) int { return b }
