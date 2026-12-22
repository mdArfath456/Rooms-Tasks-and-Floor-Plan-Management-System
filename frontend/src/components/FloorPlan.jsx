import { useEffect, useState } from "react";
import { Link, useOutletContext } from "react-router-dom";
import { api } from "../api.js";
import { useAuth } from "../auth/AuthContext.jsx";
import LoadingState from "./LoadingState.jsx";
import StatusBadge from "./StatusBadge.jsx";
import { EmptyMessage } from "../pages/Dashboard.jsx";
import { getErrorMessage } from "../utils.js";
import "./FloorPlan.css";

export default function FloorPlan() {
  const { user } = useAuth();
  const { roomId, version } = useOutletContext();
  const [plan, setPlan] = useState(null);
  const [selected, setSelected] = useState(null);
  const [tasks, setTasks] = useState([]);
  const [loading, setLoading] = useState(true);
  const [tasksLoading, setTasksLoading] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    setSelected(null);
    setTasks([]);
    if (!roomId) {
      setPlan(null);
      setLoading(false);
      return () => { active = false; };
    }
    setLoading(true);
    api("GET", `/rooms/${roomId}/floor-plan`)
      .then((data) => { if (active) { setPlan(data); setError(""); } })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [roomId, version]);

  useEffect(() => {
    let active = true;
    if (!selected) {
      setTasks([]);
      return () => { active = false; };
    }
    setTasksLoading(true);
    const path = selected.kind === "table" ? `/tables/${selected.id}/tasks` : `/seats/${selected.id}/tasks`;
    api("GET", path)
      .then((items) => { if (active) { setTasks(items); setError(""); } })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setTasksLoading(false); });
    return () => { active = false; };
  }, [selected, version]);

  if (loading) return <LoadingState label="Loading floor plan..." />;
  if (!plan) return <div className="page-stack">{error && <div className="alert alert-error" role="alert">{error}</div>}<EmptyMessage title="No room selected" detail="Choose a room from the header to view its floor plan." /></div>;

  const totals = plan.tables.reduce((all, table) => {
    const summaries = [table.task_summary, ...table.seats.map((seat) => seat.task_summary)];
    for (const summary of summaries) {
      all.total += summary.total;
      all.todo += summary.todo;
      all.in_progress += summary.in_progress;
      all.done += summary.done;
    }
    return all;
  }, { total: 0, todo: 0, in_progress: 0, done: 0 });

  function choose(kind, id, label) {
    setError("");
    setSelected({ kind, id, label });
  }

  return (
    <div className="page-stack">
      <div className="page-heading floor-heading">
        <div><p className="eyebrow">ROOM LAYOUT</p><h1>{plan.room_name} floor plan</h1><p className="page-subtitle">Select a table or seat to see the tasks visible to your account.</p></div>
        {user.role === "admin" && <Link className="button button-secondary" to="/rooms">Manage layout</Link>}
      </div>
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      <div className="floor-overview">
        <div className="floor-total"><strong>{totals.total}</strong><span>Tasks in this room</span></div>
        <SummaryCounts summary={totals} />
      </div>
      <div className="floor-layout">
        <section className="floor-tables" aria-label="Room tables">
          {plan.tables.length === 0 ? <div className="panel"><EmptyMessage title="No tables yet" detail="This room does not have any tables in its floor plan." /></div> : plan.tables.map((table) => (
            <article className="panel floor-table" key={table.id}>
              <button className={`floor-table-header ${selected?.kind === "table" && selected.id === table.id ? "floor-selected" : ""}`} onClick={() => choose("table", table.id, table.name)}>
                <span className="table-icon" aria-hidden="true">▦</span>
                <span className="table-title"><strong>{table.name}</strong><small>{table.task_summary.total} {table.task_summary.total === 1 ? "group task" : "group tasks"}</small></span>
                <SummaryCounts summary={table.task_summary} compact />
              </button>
              <div className="floor-seats">
                {table.seats.map((seat) => (
                  <button className={`floor-seat ${selected?.kind === "seat" && selected.id === seat.id ? "floor-selected" : ""}`} key={seat.id} onClick={() => choose("seat", seat.id, `${table.name} / ${seat.name}`)}>
                    <span className="seat-icon" aria-hidden="true">◉</span>
                    <span className="seat-title"><strong>{seat.name}</strong><small>{seat.assigned_user || "Unassigned"}</small></span>
                    <SummaryCounts summary={seat.task_summary} compact />
                  </button>
                ))}
                {table.seats.length === 0 && <p className="floor-empty-seats">No seats configured for this table.</p>}
              </div>
            </article>
          ))}
        </section>
        <aside className="panel floor-task-panel">
          <div className="panel-heading"><div><p className="eyebrow">TASK DETAILS</p><h2>{selected ? selected.label : "Choose a table or seat"}</h2></div></div>
          {!selected ? <EmptyMessage title="Select a location" detail="Choose a table to see group work, or a seat to see its individual tasks." /> : tasksLoading ? <LoadingState label="Loading tasks..." /> : tasks.length === 0 ? <EmptyMessage title="No tasks assigned" detail="There are no tasks available for this location." /> : (
            <ul className="floor-task-list">
              {tasks.map((task) => (
                <li key={task.id}>
                  <Link to={`/tasks/${task.id}`} className="floor-task-title">{task.title}</Link>
                  {task.description && <p>{task.description}</p>}
                  <StatusBadge status={task.status} />
                  <span className="floor-task-type">{task.assignment_type === "table" ? "Group task" : "Individual task"}</span>
                </li>
              ))}
            </ul>
          )}
        </aside>
      </div>
    </div>
  );
}

function SummaryCounts({ summary, compact = false }) {
  return (
    <span className={compact ? "summary-counts summary-counts-compact" : "summary-counts"} aria-label={`${summary.todo} to do, ${summary.in_progress} in progress, ${summary.done} done`}>
      <span className="summary-todo"><b>{summary.todo}</b>{!compact && <small>To do</small>}</span>
      <span className="summary-progress"><b>{summary.in_progress}</b>{!compact && <small>In progress</small>}</span>
      <span className="summary-done"><b>{summary.done}</b>{!compact && <small>Done</small>}</span>
    </span>
  );
}
