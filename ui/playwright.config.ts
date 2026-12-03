import { defineConfig, devices } from "@playwright/test";

// Acceptance tests drive the built page in real browsers (APP-7). Each test
// runs in light and in dark appearance. The page is one file that the tests
// open from disk, so no server runs.
export default defineConfig({
  testDir: "tests/acceptance",
  forbidOnly: true,
  // A failed test is never retried (BASE-12).
  retries: 0,
  reporter: process.env.CI ? "github" : "list",
  use: {
    trace: "retain-on-failure",
  },
  projects: [
    { name: "light", use: { ...devices["Desktop Chrome"], colorScheme: "light" } },
    { name: "dark", use: { ...devices["Desktop Chrome"], colorScheme: "dark" } },
  ],
});
