import assert from "node:assert/strict";
import test from "node:test";
import { summarizeTasks } from "./utils.js";

test("summarizeTasks counts each backend task status and total", () => {
  assert.deepEqual(summarizeTasks([
    { status: "todo" },
    { status: "in_progress" },
    { status: "done" },
    { status: "done" },
  ]), { total: 4, todo: 1, in_progress: 1, done: 2 });
});

test("summarizeTasks handles empty tasks and ignores unknown status buckets", () => {
  assert.deepEqual(summarizeTasks([]), { total: 0, todo: 0, in_progress: 0, done: 0 });
  assert.deepEqual(summarizeTasks([{ status: "unexpected" }]), { total: 1, todo: 0, in_progress: 0, done: 0 });
});
