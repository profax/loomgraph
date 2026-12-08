package store

const floor = 0

var total = Low + High

type limit struct{ High int }

func ReadsPackage(n int) int {
	if n > High {
		return retries
	}
	return floor
}

func ReadsBeforeLocal() int {
	High := High + 1
	return High
}

func ReadsAfterBlock(n int) int {
	if n > 0 {
		High := n
		n = High
	}
	return n + High
}

func ReadsMapKey() map[int]string {
	return map[int]string{High: "high"}
}

func ReadsPastFuncType(f func(High int)) {
	f(High)
}

func ReadsIndex(byLimit []func(int)) {
	byLimit[Low](1)
}

func ReadsCount() {
	retries++
}

func ReadsCase(n int) bool {
	switch n {
	case Low, High:
		return true
	}
	return false
}

func LocalParameter(High int) int { return High }

func LocalResult() (High int) { return High }

func LocalVar() int {
	var High int
	const Low = 2
	return High + Low
}

func LocalClosure() func(int) int {
	return func(High int) int { return High }
}

func LocalFor(all []int) (n int) {
	for _, High := range all {
		n += High
	}
	for Low := 0; Low < n; Low++ {
		n -= Low
	}
	return n
}

func LocalIf(f func() int) int {
	if High := f(); High > 0 {
		return 1
	} else {
		return High
	}
}

func LocalTypeSwitch(v any) any {
	switch High := v.(type) {
	case int:
		return High
	}
	return nil
}

func LocalReceive(ch chan int) int {
	select {
	case High := <-ch:
		return High
	}
}

func Writes() {
	retries = 3
}

func FieldKeys() []limit {
	return []limit{{High: 1}, limit{High: 2}}
}

func FieldKeysInPlace() any {
	return []struct{ High int }{{High: 1}}
}

// Builtin calls the language's min: the one in inside_test.go is the tests'.
func Builtin() int { return min(1, 2) }
