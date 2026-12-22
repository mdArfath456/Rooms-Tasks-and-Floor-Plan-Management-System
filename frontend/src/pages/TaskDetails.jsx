import { useCallback, useEffect, useState } from "react";
import { Link, useNavigate, useOutletContext, useParams } from "react-router-dom";
import { api } from "../api.js";
import { useAuth } from "../auth/AuthContext.jsx";
import LoadingState from "../components/LoadingState.jsx";
import StatusBadge from "../components/StatusBadge.jsx";
import { getErrorMessage, STATUSES } from "../utils.js";
import "./TaskDetails.css";

export default function TaskDetails() {
  const { taskId } = useParams();
  const { user } = useAuth();
  const { refresh } = useOutletContext();
  const navigate = useNavigate();
  const [task, setTask] = useState(null);
  const [subtasks, setSubtasks] = useState([]);
  const [location, setLocation] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [editing, setEditing] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const taskData = await api("GET", `/tasks/${taskId}`);
      const [subtaskData, plan] = await Promise.all([
        api("GET", `/tasks/${taskId}/subtasks`),
        api("GET", `/rooms/${taskData.room_id}/floor-plan`),
      ]);
      const table = plan.tables.find((item) =>
        item.id === taskData.assigned_table_id
        || item.seats.some((seat) => seat.id === taskData.assigned_seat_id),
      );
      const seat = table?.seats.find((item) => item.id === taskData.assigned_seat_id);
      setTask(taskData);
      setSubtasks(subtaskData);
      setLocation(taskData.assignment_type === "table"
        ? `${plan.room_name} · ${table?.name || "Table"}`
        : `${plan.room_name} · ${table?.name || "Table"} · ${seat?.name || "Seat"}`);
      setError("");
    } catch (requestError) {
      setError(getErrorMessage(requestError));
      setTask(null);
    } finally {
      setLoading(false);
    }
  }, [taskId]);

  useEffect(() => { load(); }, [load]);

  async function updateStatus(status) {
    try {
      await api("POST", `/tasks/${taskId}/status`, { status });
      setNotice("Task status updated.");
      setError("");
      refresh();
      await load();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
      setNotice("");
    }
  }

  async function toggleSubtask(subtask) {
    try {
      await api("POST", `/subtasks/${subtask.id}/complete`, { completed: !subtask.is_completed });
      setNotice(subtask.is_completed ? "Subtask reopened." : "Subtask completed.");
      setError("");
      refresh();
      await load();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
      setNotice("");
    }
  }

  async function saveTask(event) {
    event.preventDefault();
    const values = Object.fromEntries(new FormData(event.currentTarget));
    try {
      await api("PUT", `/tasks/${taskId}`, values);
      setEditing(false);
      setNotice("Task details saved.");
      setError("");
      await load();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
    }
  }

  async function createSubtask(event) {
    event.preventDefault();
    const form = event.currentTarget;
    const values = Object.fromEntries(new FormData(form));
    try {
      await api("POST", `/tasks/${taskId}/subtasks`, values);
      form.reset();
      setNotice("Subtask added.");
      setError("");
      refresh();
      await load();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
    }
  }

  async function deleteSubtask(subtask) {
    if (!window.confirm(`Delete “${subtask.title}”?`)) return;
    try {
      await api("DELETE", `/subtasks/${subtask.id}`);
      setNotice("Subtask deleted.");
      setError("");
      refresh();
      await load();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
    }
  }

  async function deleteTask() {
    if (!window.confirm(`Delete “${task.title}” and all its subtasks? This cannot be undone.`)) return;
    try {
      await api("DELETE", `/tasks/${taskId}`);
      refresh();
      navigate(user.role === "admin" ? "/tasks" : "/my-tasks", { replace: true });
    } catch (requestError) {
      setError(getErrorMessage(requestError));
    }
  }

  if (loading) return <LoadingState label="Loading task details..." />;
  if (!task) return <div className="page-stack"><div className="alert alert-error" role="alert">{error || "This task could not be loaded."}</div><Link className="button button-secondary back-button" to={user.role === "admin" ? "/tasks" : "/my-tasks"}>Back to tasks</Link></div>;

  const completed = subtasks.filter((subtask) => subtask.is_completed).length;
  const progress = subtasks.length ? Math.round((completed / subtasks.length) * 100) : 0;

  return (
    <div className="page-stack">
      <div className="breadcrumbs"><Link to={user.role === "admin" ? "/tasks" : "/my-tasks"}>Tasks</Link><span>/</span><span>{task.title}</span></div>
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      {notice && <div className="alert alert-success" role="status">{notice}</div>}
      <section className="panel task-detail-header">
        <div className="task-detail-title">
          <div className="task-detail-meta"><span className="assignment-label">{task.assignment_type === "table" ? "Group task" : "Individual task"}</span><StatusBadge status={task.status} /></div>
          {editing ? (
            <form className="task-edit-form" onSubmit={saveTask}>
              <label>Task title<input name="title" defaultValue={task.title} required maxLength={200} /></label>
              <label>Description<textarea name="description" rows={4} defaultValue={task.description} maxLength={2000} /></label>
              <div className="form-actions"><button className="button button-primary">Save details</button><button type="button" className="button button-secondary" onClick={() => setEditing(false)}>Cancel</button></div>
            </form>
          ) : (
            <>
              <h1>{task.title}</h1>
              <p className="task-description">{task.description || "No description has been added."}</p>
            </>
          )}
        </div>
        <div className="task-detail-controls">
          <label htmlFor="task-status">Status</label>
          <select id="task-status" value={task.status} onChange={(event) => updateStatus(event.target.value)}>
            {STATUSES.map((status) => <option key={status.key} value={status.key}>{status.label}</option>)}
          </select>
          {user.role === "admin" && !editing && <button className="button button-secondary" onClick={() => setEditing(true)}>Edit task</button>}
          {user.role === "admin" && <button className="button button-danger-quiet" onClick={deleteTask}>Delete task</button>}
        </div>
      </section>

      <section className="detail-grid">
        <div className="panel subtask-panel">
          <div className="panel-heading"><div><h2>Subtasks</h2><p>{completed} of {subtasks.length} complete</p></div><strong className="progress-percentage">{progress}%</strong></div>
          <div className="detail-progress"><span style={{ width: `${progress}%` }} /></div>
          {subtasks.length === 0 ? <p className="inline-empty">No subtasks for this task.</p> : (
            <ul className="subtask-list">
              {subtasks.map((subtask) => (
                <li key={subtask.id} className={subtask.is_completed ? "subtask-item subtask-complete" : "subtask-item"}>
                  <label><input type="checkbox" checked={Boolean(subtask.is_completed)} onChange={() => toggleSubtask(subtask)} /><span><strong>{subtask.title}</strong>{subtask.description && <small>{subtask.description}</small>}</span></label>
                  {user.role === "admin" && <button className="text-button text-danger" onClick={() => deleteSubtask(subtask)}>Remove</button>}
                </li>
              ))}
            </ul>
          )}
          {user.role === "admin" && (
            <form className="add-subtask-form" onSubmit={createSubtask}>
              <label htmlFor="subtask-title">Add a subtask</label>
              <div><input id="subtask-title" name="title" placeholder="Subtask title" maxLength={200} required /><button className="button button-secondary">Add</button></div>
            </form>
          )}
        </div>
        <aside className="panel detail-info">
          <h2>Task information</h2>
          <InfoRow label="Assignment" value={task.assignment_type === "table" ? "Group task" : "Individual task"} />
          <InfoRow label="Location" value={location} />
          <InfoRow label="Created" value={task.created_at ? new Date(task.created_at).toLocaleDateString() : "—"} />
          <InfoRow label="Last updated" value={task.updated_at ? new Date(task.updated_at).toLocaleDateString() : "—"} />
          <p className="permission-note">Your available actions are checked by the Rust API for this task's assignment.</p>
        </aside>
      </section>
    </div>
  );
}

function InfoRow({ label, value }) {
  return <div className="info-row"><span>{label}</span><strong>{value}</strong></div>;
}
