// Loaded into a hub with --require: its clock runs 50 ms behind the test's. On Windows each process
// reads the time its own way, and two processes' clocks can be that far apart; what the hub and a
// window compare must not depend on their clocks agreeing.
const now = Date.now;
Date.now = () => now() - 50;
