import { useCallback, useEffect, useState } from "react";
import { api } from "../api.js";

const COLUMNS = [
  { key: "todo", title: "To do" },
  { key: "in_progress", title: "In progress" },
  { key: "done", title: "Done" },
];

function TaskCard({ task, version, onChanged, onError }) {
  const [subtasks, setSubtasks] = useState([]);

  useEffect(() => {
    api("GET", `/tasks/${task.id}/subtasks`).then(setSubtasks).catch(() => setSubtasks([]));
  }, [task.id, version]);

  async function move(status) {
    try {
      await api("POST", `/tasks/${task.id}/status`, { status });
      onChanged();
    } catch (e) {
      onError(e.message);
    }
  }

  async function toggle(subtask) {
    try {
      await api("POST", `/subtasks/${subtask.id}/complete`, { completed: !subtask.is_completed });
      onChanged();
    } catch (e) {
      onError(e.message);
    }
  }

  const { total, completed, percentage } = task.subtask_progress;
  return (
    <article className="card task">
      <h3>{task.title}</h3>
      {task.description && <p className="muted">{task.description}</p>}
      <p className="badge">
        {task.assignment.type === "table" ? "Table" : "Seat"}: {task.assignment.name}
      </p>
      <div className="progress" aria-label={`${completed} of ${total} subtasks done`}>
        <div style={{ width: `${percentage}%` }} />
      </div>
      <small>{completed}/{total} subtasks ({percentage}%)</small>
      {subtasks.length > 0 && (
        <ul className="subtasks">
          {subtasks.map((s) => (
            <li key={s.id}>
              <label>
                <input type="checkbox" checked={!!s.is_completed} onChange={() => toggle(s)} />
                {s.title}
              </label>
            </li>
          ))}
        </ul>
      )}
      <div className="moves">
        {COLUMNS.filter((c) => c.key !== task.status).map((c) => (
          <button key={c.key} onClick={() => move(c.key)}>Move to {c.title}</button>
        ))}
      </div>
    </article>
  );
}

export default function Kanban({ roomId, version, onChanged }) {
  const [board, setBoard] = useState(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    api("GET", `/rooms/${roomId}/kanban`)
      .then((data) => {
        setBoard(data);
        setError("");
      })
      .catch((e) => setError(e.message));
  }, [roomId]);

  useEffect(load, [load, version]);

  if (!board) return <p>{error || "Loading board..."}</p>;
  return (
    <>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="board">
        {COLUMNS.map((c) => (
          <section key={c.key} className="column" aria-label={c.title}>
            <h2>{c.title} <span className="count">{board[c.key].length}</span></h2>
            {board[c.key].map((task) => (
              <TaskCard key={task.id} task={task} version={version} onChanged={onChanged} onError={setError} />
            ))}
            {board[c.key].length === 0 && <p className="muted">No tasks</p>}
          </section>
        ))}
      </div>
    </>
  );
}
