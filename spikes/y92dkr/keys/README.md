# Test trust material (throwaway)

Made for the S8 spike only. None of this protects anything.

- `root.pub`: public half of a test root key. Its secret half signed `keys.json` once and was then deleted.
- `keys.json` + `keys.json.sig`: lists the test release key `rel-test`.
- The secret half of `rel-test` is the repository secret `S8_TEST_FEED_KEY` of `denizgolbas/faustian`. No copy exists elsewhere. Delete that secret when the spike is closed.

This set was made when v3 moved to the public repository; it has not been exercised in CI yet (RAPOR.md §10).

The product's real root key is made offline by the owner and never reaches CI (plan/08-deep §3.5).
