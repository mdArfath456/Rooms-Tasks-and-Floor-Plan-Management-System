import { useEffect, useState } from "react";
import { Link, useOutletContext } from "react-router-dom";
import { api } from "../api.js";
import LoadingState from "./LoadingState.jsx";
import StatusBadge from "./StatusBadge.jsx";
import { EmptyMessage } from "../pages/Dashboard.jsx";
import { getErrorMessage, STATUSES } from "../utils.js";
import "./Kanban.css";

export default function Kanban() {
  const { roomId, version, refresh } = useOutletContext();
  const [board, setBoard] = useState(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busyTask, setBusyTask] = useState("");
  const [draggedTaskId, setDraggedTaskId] = useState("");
  const [dragOverStatus, setDragOverStatus] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    let active = true;
    if (!roomId) {
      setBoard(null);
      setLoading(false);
      return () => { active = false; };
    }
    setLoading(true);
    api("GET", `/rooms/${roomId}/kanban`)
      .then((data) => { if (active) { setBoard(data); setError(""); } })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [roomId, version]);

  async function moveTask(task, status) {
    if (!task || task.status === status) return;
    const snapshot = board ? JSON.parse(JSON.stringify(board)) : null;
    const sourceStatus = task.status;

    setBoard((current) => {
      if (!current) return current;
      const next = {
        todo: [...(current.todo || [])],
        in_progress: [...(current.in_progress || [])],
        done: [...(current.done || [])],
      };
      Object.keys(next).forEach((key) => {
        next[key] = next[key].filter((item) => item.id !== task.id);
      });
      next[status] = [{ ...task, status }, ...next[status]];
      return next;
    });

    setBusyTask(task.id);
    try {
      await api("POST", `/tasks/${task.id}/status`, { status });
      setError("");
      setNotice(status === "done" && sourceStatus !== "done" ? "Task completed successfully." : "");
      refresh();
    } catch (requestError) {
      if (snapshot) setBoard(snapshot);
      setError(getErrorMessage(requestError));
      setNotice("");
    } finally {
      setBusyTask("");
      setDraggedTaskId("");
      setDragOverStatus("");
    }
  }

  function startDrag(event, task) {
    setDraggedTaskId(task.id);
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", task.id);
  }

  function dropTask(event, status) {
    event.preventDefault();
    const taskId = event.dataTransfer.getData("text/plain") || draggedTaskId;
    const task = ["todo", "in_progress", "done"]
      .flatMap((key) => board?.[key] || [])
      .find((item) => item.id === taskId);
    setDragOverStatus("");
    if (task) moveTask(task, status);
  }

  if (loading) return <LoadingState label="Loading Kanban board..." />;
  if (!board) return <div className="page-stack">{error && <div className="alert alert-error" role="alert">{error}</div>}<EmptyMessage title="No room selected" detail="Choose a room from the header to view its tasks." /></div>;

  return (
    <div className="page-stack">
      <div className="page-heading">
        <div><p className="eyebrow">TEAM WORKFLOW</p><h1>Kanban board</h1><p className="page-subtitle">Track authorized work from start to completion.</p></div>
      </div>
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      {notice && <div className="alert alert-success kanban-notice" role="status">{notice}</div>}
      <div className="kanban-board">
        {STATUSES.map((column) => {
          const items = board[column.key] || [];
          return (
            <section
              className={`kanban-column column-${column.key}${dragOverStatus === column.key ? " kanban-column-dragover" : ""}`}
              key={column.key}
              aria-label={`${column.label} tasks`}
              onDragEnter={(event) => {
                event.preventDefault();
                setDragOverStatus(column.key);
              }}
              onDragOver={(event) => {
                event.preventDefault();
                event.dataTransfer.dropEffect = "move";
              }}
              onDragLeave={(event) => {
                if (!event.currentTarget.contains(event.relatedTarget)) setDragOverStatus("");
              }}
              onDrop={(event) => dropTask(event, column.key)}
            >
              <div className="kanban-column-heading"><div><span className={`column-dot dot-${column.key}`} /><h2>{column.label}</h2></div><span className="column-count">{items.length}</span></div>
              <div className="kanban-cards">
                {items.map((task) => (
                  <article
                    className={`kanban-card${draggedTaskId === task.id ? " kanban-card-dragging" : ""}`}
                    key={task.id}
                    draggable={busyTask !== task.id}
                    onDragStart={(event) => startDrag(event, task)}
                    onDragEnd={() => {
                      setDraggedTaskId("");
                      setDragOverStatus("");
                    }}
                  >
                    <div className="kanban-card-top"><span className="assignment-label">{task.assignment.type === "table" ? "Group task" : "Individual"}</span><StatusBadge status={task.status} /></div>
                    <Link className="kanban-task-title" to={`/tasks/${task.id}`}>{task.title}</Link>
                    {task.description && <p className="kanban-description">{task.description}</p>}
                    <div className="kanban-assignee"><span className="assignee-dot" />{task.assignment.name}</div>
                    <div className="kanban-progress-head"><span>Subtasks</span><strong>{task.subtask_progress.completed}/{task.subtask_progress.total}</strong></div>
                    <div className="kanban-progress" aria-label={`${task.subtask_progress.percentage}% subtasks complete`}><span style={{ width: `${task.subtask_progress.percentage}%` }} /></div>
                    <div className="kanban-card-footer">
                      <Link className="text-link" to={`/tasks/${task.id}`}>Open details</Link>
                      <div className="kanban-status-actions" aria-label={`Move ${task.title}`}>
                        {STATUSES.filter((item) => item.key !== task.status).map((item) => (
                          <button
                            type="button"
                            className="kanban-status-button"
                            key={item.key}
                            disabled={busyTask === task.id}
                            onClick={() => moveTask(task, item.key)}
                            aria-label={`Move ${task.title} to ${item.label}`}
                          >
                            {item.label}
                          </button>
                        ))}
                      </div>
                    </div>
                  </article>
                ))}
                {items.length === 0 && <div className="kanban-empty">No tasks in this column.</div>}
              </div>
            </section>
          );
        })}
      </div>
    </div>
  );
}
