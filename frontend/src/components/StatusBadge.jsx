const LABELS = { todo: "To do", in_progress: "In progress", done: "Done" };

export default function StatusBadge({ status }) {
  return <span className={`status-badge status-${status}`}>{LABELS[status] || status}</span>;
}
