import { useEffect, useMemo, useState } from "react";
import { Link, useOutletContext } from "react-router-dom";
import { api } from "../api.js";
import { useAuth } from "../auth/AuthContext.jsx";
import LoadingState from "../components/LoadingState.jsx";
import StatusBadge from "../components/StatusBadge.jsx";
import { EmptyMessage } from "./Dashboard.jsx";
import { getErrorMessage, STATUSES } from "../utils.js";
import "./TasksPage.css";

export default function TasksPage({ personal = false }) {
  const { user } = useAuth();
  const { roomId, version, refresh } = useOutletContext();
  const [tasks, setTasks] = useState([]);
  const [targets, setTargets] = useState({ tables: [], seats: [] });
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [assignmentType, setAssignmentType] = useState("table");

  useEffect(() => {
    let active = true;
    setLoading(true);
    if (!roomId) {
      setTasks([]);
      setTargets({ tables: [], seats: [] });
      setLoading(false);
      return () => { active = false; };
    }
    const taskRequest = personal
      ? api("GET", "/me/tasks").then((items) => items.filter((task) => task.room_id === roomId))
      : api("GET", `/rooms/${roomId}/tasks`);
    const targetRequest = personal ? Promise.resolve(null) : api("GET", `/rooms/${roomId}/floor-plan`);
    Promise.all([taskRequest, targetRequest])
      .then(([taskList, plan]) => {
        if (!active) return;
        setTasks(taskList);
        setTargets(plan ? {
          tables: plan.tables.map((table) => ({ id: table.id, name: table.name })),
          seats: plan.tables.flatMap((table) => table.seats.map((seat) => ({
            id: seat.id,
            name: `${table.name} · ${seat.name}`,
          }))),
        } : { tables: [], seats: [] });
        setError("");
      })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [personal, roomId, version]);

  const orderedTasks = useMemo(() => [...tasks].sort((a, b) => b.created_at.localeCompare(a.created_at)), [tasks]);
  const assignmentOptions = assignmentType === "table" ? targets.tables : targets.seats;
  const heading = personal ? "My tasks" : "Task management";

  async function createTask(event) {
    event.preventDefault();
    const form = event.currentTarget;
    const values = Object.fromEntries(new FormData(form));
    const payload = {
      title: values.title,
      description: values.description,
      room_id: roomId,
      assignment_type: assignmentType,
      assigned_table_id: assignmentType === "table" ? values.target : null,
      assigned_seat_id: assignmentType === "seat" ? values.target : null,
    };
    try {
      await api("POST", "/tasks", payload);
      form.reset();
      setNotice("Task created.");
      setError("");
      refresh();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
      setNotice("");
    }
  }

  async function deleteTask(task) {
    if (!window.confirm(`Delete “${task.title}” and its subtasks? This cannot be undone.`)) return;
    try {
      await api("DELETE", `/tasks/${task.id}`);
      setNotice("Task deleted.");
      setError("");
      refresh();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
    }
  }

  return (
    <div className="page-stack">
      <div className="page-heading">
        <div><p className="eyebrow">{personal ? "YOUR WORK" : "TEAM WORK"}</p><h1>{heading}</h1><p className="page-subtitle">{personal ? "Tasks you can access through your assigned seat." : "Create and organize group and individual work."}</p></div>
        {personal && <Link className="button button-secondary" to="/kanban">Open Kanban board</Link>}
      </div>
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      {notice && <div className="alert alert-success" role="status">{notice}</div>}

      {!personal && (
        <form className="panel task-create-panel" onSubmit={createTask}>
          <div className="panel-heading"><div><h2>Create a task</h2><p>Choose whether the work belongs to a table group or one seat.</p></div></div>
          <div className="task-form-grid">
            <label>Task title<input name="title" placeholder="e.g. Prepare weekly report" maxLength={200} required /></label>
            <label>Assignment type<select value={assignmentType} onChange={(event) => setAssignmentType(event.target.value)}><option value="table">Group task · table</option><option value="seat">Individual task · seat</option></select></label>
            <label className="task-description-field">Description <span className="optional-label">Optional</span><textarea name="description" rows={2} placeholder="Add context for the assignee" maxLength={2000} /></label>
            <label>Assign to<select name="target" required key={`${assignmentType}-${targets.tables.length}-${targets.seats.length}`}><option value="">Choose {assignmentType}</option>{assignmentOptions.map((option) => <option key={option.id} value={option.id}>{option.name}</option>)}</select></label>
          </div>
          <div className="form-actions"><button className="button button-primary" disabled={!roomId || assignmentOptions.length === 0}>Create task</button></div>
          {roomId && assignmentOptions.length === 0 && <p className="field-hint">Add a {assignmentType} in Rooms & seating before assigning a task.</p>}
        </form>
      )}

      <section className="panel task-list-panel">
        <div className="panel-heading"><div><h2>{personal ? "Assigned to you" : "Tasks in this room"}</h2><p>{personal ? "Only tasks authorized for your seat are shown." : `${orderedTasks.length} ${orderedTasks.length === 1 ? "task" : "tasks"} in the selected room`}</p></div></div>
        {loading ? <LoadingState label="Loading tasks..." /> : orderedTasks.length === 0 ? (
          <EmptyMessage title="No tasks found" detail={personal ? "There are no tasks available for this room and seat." : "Create a task above to get started."} />
        ) : (
          <div className="task-table-wrap">
            <table className="task-table">
              <thead><tr><th>Task</th><th>Assignment</th><th>Status</th><th>Created</th><th><span className="sr-only">Actions</span></th></tr></thead>
              <tbody>
                {orderedTasks.map((task) => <tr key={task.id}>
                  <td><Link className="table-task-title" to={`/tasks/${task.id}`}>{task.title}</Link><small>{task.description || "No description"}</small></td>
                  <td><span className="assignment-label">{task.assignment_type === "table" ? "Group task" : "Individual task"}</span></td>
                  <td><StatusBadge status={task.status} /></td>
                  <td className="date-cell">{task.created_at ? new Date(task.created_at).toLocaleDateString() : "—"}</td>
                  <td className="task-row-actions"><Link className="text-link" to={`/tasks/${task.id}`}>Details</Link>{!personal && user.role === "admin" && <button className="text-button text-danger" onClick={() => deleteTask(task)}>Delete</button>}</td>
                </tr>)}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

export function StatusOptions({ current }) {
  return STATUSES.filter((status) => status.key !== current).map((status) => <option key={status.key} value={status.key}>{status.label}</option>);
}
