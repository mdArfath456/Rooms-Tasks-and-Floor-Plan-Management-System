import { useCallback, useEffect, useState } from "react";
import { api } from "../api.js";

export default function Admin({ roomId, version, onChanged }) {
  const [plan, setPlan] = useState(null);
  const [users, setUsers] = useState([]);
  const [tasks, setTasks] = useState([]);
  const [message, setMessage] = useState("");
  const [isError, setIsError] = useState(false);

  const load = useCallback(async () => {
    setUsers(await api("GET", "/users"));
    if (roomId) {
      setPlan(await api("GET", `/rooms/${roomId}/floor-plan`));
      setTasks(await api("GET", `/rooms/${roomId}/tasks`));
    } else {
      setPlan(null);
      setTasks([]);
    }
  }, [roomId]);

  useEffect(() => {
    load().catch((e) => { setIsError(true); setMessage(e.message); });
  }, [load, version]);

  async function run(event, action, success) {
    event.preventDefault();
    const form = event.currentTarget;
    try {
      await action(Object.fromEntries(new FormData(form)));
      setIsError(false);
      setMessage(success);
      form.reset();
      onChanged();
    } catch (e) {
      setIsError(true);
      setMessage(e.message);
    }
  }

  const tables = plan?.tables || [];
  const seats = tables.flatMap((t) => t.seats.map((s) => ({ ...s, label: `${t.name} / ${s.name}` })));
  const regularUsers = users.filter((u) => u.role === "user");

  return (
    <div className="admin">
      {message && <p className={isError ? "error" : "success"} role="status">{message}</p>}

      <form className="card" onSubmit={(e) => run(e, (v) => api("POST", "/rooms", v), "Room created")}>
        <h2>New room</h2>
        <input name="name" placeholder="Room name" required maxLength={100} />
        <input name="description" placeholder="Description (optional)" />
        <button className="primary">Create room</button>
      </form>

      <form className="card" onSubmit={(e) => run(e, (v) => api("POST", `/rooms/${roomId}/tables`, v), "Table created")}>
        <h2>New table</h2>
        <input name="name" placeholder="Table name" required maxLength={100} />
        <button className="primary" disabled={!roomId}>Add table to this room</button>
      </form>

      <form className="card" onSubmit={(e) => run(e, (v) => api("POST", `/tables/${v.table_id}/seats`, { seat_name: v.seat_name }), "Seat created")}>
        <h2>New seat</h2>
        <select name="table_id" required>
          <option value="">Choose table</option>
          {tables.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
        </select>
        <input name="seat_name" placeholder="Seat name or number" required maxLength={100} />
        <button className="primary">Add seat</button>
      </form>

      <form className="card" onSubmit={(e) => run(e, (v) => api("POST", `/seats/${v.seat_id}/assign-user`, { user_id: v.user_id }), "User assigned")}>
        <h2>Assign user to seat</h2>
        <select name="user_id" required>
          <option value="">Choose user</option>
          {regularUsers.map((u) => <option key={u.id} value={u.id}>{u.username}</option>)}
        </select>
        <select name="seat_id" required>
          <option value="">Choose seat</option>
          {seats.map((s) => <option key={s.id} value={s.id}>{s.label}</option>)}
        </select>
        <button className="primary">Assign</button>
      </form>

      <TaskForm roomId={roomId} tables={tables} seats={seats} run={run} />

      <form className="card" onSubmit={(e) => run(e, (v) => api("POST", `/tasks/${v.task_id}/subtasks`, { title: v.title }), "Subtask added")}>
        <h2>Add subtask</h2>
        <select name="task_id" required>
          <option value="">Choose task</option>
          {tasks.map((t) => <option key={t.id} value={t.id}>{t.title}</option>)}
        </select>
        <input name="title" placeholder="Subtask title" required maxLength={200} />
        <button className="primary">Add subtask</button>
      </form>
    </div>
  );
}

function TaskForm({ roomId, tables, seats, run }) {
  const [type, setType] = useState("table");
  const create = (v) =>
    api("POST", "/tasks", {
      title: v.title,
      description: v.description,
      room_id: roomId,
      assignment_type: type,
      assigned_table_id: type === "table" ? v.target : null,
      assigned_seat_id: type === "seat" ? v.target : null,
    });
  const options = type === "table" ? tables.map((t) => [t.id, t.name]) : seats.map((s) => [s.id, s.label]);

  return (
    <form className="card" onSubmit={(e) => run(e, create, "Task created")}>
      <h2>New task</h2>
      <input name="title" placeholder="Title" required maxLength={200} />
      <textarea name="description" placeholder="Description" rows={2} />
      <select value={type} onChange={(e) => setType(e.target.value)} aria-label="Assignment type">
        <option value="table">Group task (table)</option>
        <option value="seat">Individual task (seat)</option>
      </select>
      <select name="target" required key={type}>
        <option value="">Choose {type}</option>
        {options.map(([id, label]) => <option key={id} value={id}>{label}</option>)}
      </select>
      <button className="primary" disabled={!roomId}>Create task</button>
    </form>
  );
}
