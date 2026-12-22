export const STATUSES = [
  { key: "todo", label: "To do" },
  { key: "in_progress", label: "In progress" },
  { key: "done", label: "Done" },
];

export function summarizeTasks(tasks) {
  return tasks.reduce(
    (summary, task) => {
      summary.total += 1;
      if (Object.prototype.hasOwnProperty.call(summary, task.status)) summary[task.status] += 1;
      return summary;
    },
    { total: 0, todo: 0, in_progress: 0, done: 0 },
  );
}

export function getErrorMessage(error) {
  return error instanceof Error ? error.message : "Something went wrong. Please try again.";
}
