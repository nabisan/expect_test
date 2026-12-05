# Move async_kernel and async_unix tests to expect tests

- STATUS: OPEN
- PRIORITY: 60

Scenario traces (scheduler cycles, timer fires, writer pushback) printed and
checked whole instead of per-field assert_eq.
