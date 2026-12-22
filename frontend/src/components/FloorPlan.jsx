import { useEffect, useState } from "react";
import { api } from "../api.js";

function Counts({ summary }) {
  return (
    <span className="counts" title="to do / in progress / done">
      <b className="c-todo">{summary.todo}</b>
      <b className="c-progress">{summary.in_progress}</b>
      <b className="c-done">{summary.done}</b>
    </span>
  );
}

export default function FloorPlan({ roomId, version }) {
  const [plan, setPlan] = useState(null);
  const [selected, setSelected] = useState(null);
  const [tasks, setTasks] = useState([]);
  const [error, setError] = useState("");

  useEffect(() => {
    api("GET", `/rooms/${roomId}/floor-plan`).then(setPlan).catch((e) => setError(e.message));
  }, [roomId, version]);

  useEffect(() => {
    setSelected(null);
  }, [roomId]);

  useEffect(() => {
    if (!selected) return setTasks([]);
    const path = selected.kind === "table" ? `/tables/${selected.id}/tasks` : `/seats/${selected.id}/tasks`;
    api("GET", path).then(setTasks).catch((e) => setError(e.message));
  }, [selected, version]);

  if (!plan) return <p>{error || "Loading floor plan..."}</p>;
  const pick = (kind, id, name) => setSelected({ kind, id, name });

  return (
    <div className="floor-layout">
      <div>
        <p className="muted">
          Counts: <b className="c-todo">to do</b> <b className="c-progress">in progress</b> <b className="c-done">done</b>
        </p>
        <div className="tables">
          {plan.tables.map((t) => (
            <section key={t.id} className="card table">
              <button className="table-head" onClick={() => pick("table", t.id, t.name)}>
                {t.name} <Counts summary={t.task_summary} />
              </button>
              <div className="seats">
                {t.seats.map((s) => (
                  <button
                    key={s.id}
                    className={selected?.id === s.id ? "seat selected" : "seat"}
                    onClick={() => pick("seat", s.id, `${t.name} / ${s.name}`)}
                  >
                    <strong>{s.name}</strong>
                    <small>{s.assigned_user || "empty"}</small>
                    <Counts summary={s.task_summary} />
                  </button>
                ))}
              </div>
            </section>
          ))}
          {plan.tables.length === 0 && <p className="muted">No tables in this room yet.</p>}
        </div>
      </div>
      <aside className="card side">
        <h2>{selected ? `${selected.kind === "table" ? "Table" : "Seat"} ${selected.name}` : "Tasks"}</h2>
        {!selected && <p className="muted">Select a table or seat.</p>}
        {selected && tasks.length === 0 && <p className="muted">No tasks assigned.</p>}
        {error && <p className="error" role="alert">{error}</p>}
        <ul className="plain">
          {tasks.map((task) => (
            <li key={task.id}>
              <strong>{task.title}</strong>
              <span className={`status s-${task.status}`}>{task.status.replace("_", " ")}</span>
            </li>
          ))}
        </ul>
      </aside>
    </div>
  );
}
