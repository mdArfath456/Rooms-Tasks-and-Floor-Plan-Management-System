import { useEffect, useState } from "react";
import { Link, useOutletContext } from "react-router-dom";
import { api } from "../api.js";
import LoadingState from "../components/LoadingState.jsx";
import { EmptyMessage } from "./Dashboard.jsx";
import { getErrorMessage } from "../utils.js";
import "./RoomsPage.css";

export default function RoomsPage({ seatingOnly = false }) {
  const { rooms, roomId, version, refresh } = useOutletContext();
  const [room, setRoom] = useState(null);
  const [plan, setPlan] = useState(null);
  const [loading, setLoading] = useState(Boolean(roomId));
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    let active = true;
    if (!roomId) {
      setRoom(null);
      setPlan(null);
      setLoading(false);
      return () => { active = false; };
    }
    setLoading(true);
    Promise.all([api("GET", `/rooms/${roomId}`), api("GET", `/rooms/${roomId}/floor-plan`)])
      .then(([roomData, floorPlan]) => {
        if (!active) return;
        setRoom(roomData);
        setPlan(floorPlan);
        setError("");
      })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [roomId, version]);

  async function submit(action, successMessage) {
    try {
      await action();
      setNotice(successMessage);
      setError("");
      refresh();
      return true;
    } catch (requestError) {
      setError(getErrorMessage(requestError));
      setNotice("");
      return false;
    }
  }

  async function deleteRoom() {
    if (!room || !window.confirm("Deleting this room also deletes its tables, seats, and tasks. This cannot be undone. Continue?")) return;
    await submit(() => api("DELETE", `/rooms/${room.id}`), "Room deleted.");
  }

  return (
    <div className="page-stack">
      <div className="page-heading">
        <div>        <p className="eyebrow">WORKSPACE SETUP</p><h1>{seatingOnly ? "Tables & seats" : "Rooms"}</h1><p className="page-subtitle">{seatingOnly ? "Manage the tables and individual seats in the selected room." : "Create rooms and update their names and descriptions."}</p></div>
        {seatingOnly && <Link className="button button-secondary" to="/rooms">Manage rooms</Link>}
      </div>
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      {notice && <div className="alert alert-success" role="status">{notice}</div>}

      {!seatingOnly && <section className="rooms-top-grid">
        <form className="panel form-panel" onSubmit={(event) => {
          event.preventDefault();
          const form = event.currentTarget;
          const values = Object.fromEntries(new FormData(form));
          submit(async () => { await api("POST", "/rooms", values); form.reset(); }, "Room created.");
        }}>
          <div className="panel-heading"><div><h2>Create a room</h2><p>Add a new room to your workspace.</p></div></div>
          <label>Room name<input name="name" placeholder="e.g. Studio North" required maxLength={100} /></label>
          <label>Description <span className="optional-label">Optional</span><textarea name="description" rows={3} placeholder="What is this room used for?" maxLength={1000} /></label>
          <button className="button button-primary">Create room</button>
        </form>

        {loading ? <div className="panel"><LoadingState label="Loading room..." /></div> : room ? (
          <form className="panel form-panel" onSubmit={(event) => {
            event.preventDefault();
            const values = Object.fromEntries(new FormData(event.currentTarget));
            submit(() => api("PUT", `/rooms/${room.id}`, values), "Room details saved.");
          }}>
            <div className="panel-heading"><div><h2>Room details</h2><p>Update or remove the selected room.</p></div><span className="room-count">{rooms.length} {rooms.length === 1 ? "room" : "rooms"}</span></div>
            <label>Room name<input name="name" defaultValue={room.name} required maxLength={100} key={`${room.id}-${room.name}`} /></label>
            <label>Description<textarea name="description" rows={3} defaultValue={room.description} maxLength={1000} key={`${room.id}-${room.description}`} /></label>
            <div className="form-actions"><button className="button button-primary">Save changes</button><button type="button" className="button button-danger-quiet" onClick={deleteRoom}>Delete room</button></div>
          </form>
        ) : (
          <div className="panel"><EmptyMessage title="Select a room" detail="Choose a room from the header to manage its tables and seats." /></div>
        )}
      </section>}

      {!seatingOnly && room && <Link className="rooms-layout-link" to="/tables-seats"><span><strong>Manage tables & seats</strong><small>Add or rename tables, manage seats, and view assignments.</small></span><span aria-hidden="true">→</span></Link>}
      {seatingOnly && loading && roomId && <div className="panel"><LoadingState label="Loading tables and seats..." /></div>}
      {seatingOnly && !loading && !roomId && <div className="panel"><EmptyMessage title="No room selected" detail="Create or select a room before managing its tables and seats." /><Link className="button button-primary room-create-link" to="/rooms">Go to room management</Link></div>}
      {seatingOnly && !loading && plan && (
        <section className="panel seating-panel">
          <div className="panel-heading">
            <div><h2>Tables & seats</h2><p>Manage the floor layout for <strong>{plan.room_name}</strong>.</p></div>
            <span className="room-count">{plan.tables.length} {plan.tables.length === 1 ? "table" : "tables"}</span>
          </div>
          <form className="inline-create-form" onSubmit={(event) => {
            event.preventDefault();
            const form = event.currentTarget;
            const values = Object.fromEntries(new FormData(form));
            submit(async () => { await api("POST", `/rooms/${roomId}/tables`, values); form.reset(); }, "Table created.");
          }}>
            <label htmlFor="new-table-name">Add a table</label>
            <div><input id="new-table-name" name="name" placeholder="Table name" maxLength={100} required /><button className="button button-primary">Add table</button></div>
          </form>
          {plan.tables.length === 0 ? <EmptyMessage title="No tables yet" detail="Add a table to start building this room's floor plan." /> : (
            <div className="managed-tables">
              {plan.tables.map((table) => (
                <TableEditor key={table.id} table={table} onSubmit={submit} />
              ))}
            </div>
          )}
        </section>
      )}
    </div>
  );
}

function TableEditor({ table, onSubmit }) {
  const [editing, setEditing] = useState(false);
  const [seatName, setSeatName] = useState("");

  return (
    <article className="managed-table">
      <div className="managed-table-heading">
        {editing ? (
          <form className="rename-form" onSubmit={(event) => {
            event.preventDefault();
            const name = new FormData(event.currentTarget).get("name");
            onSubmit(() => api("PUT", `/tables/${table.id}`, { name }), "Table name updated.")
              .then((updated) => { if (updated) setEditing(false); });
          }}>
            <input name="name" defaultValue={table.name} maxLength={100} required aria-label="Table name" />
            <button className="button button-secondary button-small">Save</button>
          </form>
        ) : <h3>{table.name}</h3>}
        <div className="managed-actions">
          <button className="button button-secondary button-small" onClick={() => setEditing((current) => !current)}>{editing ? "Cancel" : "Rename"}</button>
          <button className="button button-danger-quiet button-small" onClick={() => {
            if (window.confirm("Deleting this table also removes its seats and tasks. Continue?")) onSubmit(() => api("DELETE", `/tables/${table.id}`), "Table deleted.");
          }}>Delete</button>
        </div>
      </div>
      <div className="managed-table-meta">
        <span>{table.seats.length} {table.seats.length === 1 ? "seat" : "seats"}</span>
        <span>{table.task_summary.total} {table.task_summary.total === 1 ? "task" : "tasks"}</span>
      </div>
      {table.seats.length > 0 && (
        <div className="managed-seats">
          {table.seats.map((seat) => <SeatEditor key={seat.id} seat={seat} onSubmit={onSubmit} />)}
        </div>
      )}
      <form className="add-seat-form" onSubmit={(event) => {
        event.preventDefault();
        const seat_name = seatName.trim();
        onSubmit(async () => {
          await api("POST", `/tables/${table.id}/seats`, { seat_name });
          setSeatName("");
        }, "Seat added.");
      }}>
        <input aria-label={`New seat for ${table.name}`} value={seatName} onChange={(event) => setSeatName(event.target.value)} placeholder="New seat name" maxLength={100} required />
        <button className="button button-secondary button-small">Add seat</button>
      </form>
    </article>
  );
}

function SeatEditor({ seat, onSubmit }) {
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState(seat.name);

  async function updateSeat(event) {
    event.preventDefault();
    const updated = await onSubmit(() => api("PUT", `/seats/${seat.id}`, { seat_name: name.trim() }), "Seat name updated.");
    if (updated) setEditing(false);
  }

  function removeSeat() {
    if (!window.confirm("Delete this seat and its tasks? Continue?")) return;
    onSubmit(() => api("DELETE", `/seats/${seat.id}`), "Seat deleted.");
  }

  return (
    <div className="managed-seat">
      <div className="seat-summary">
        {editing ? (
          <form className="rename-form" onSubmit={updateSeat}>
            <input aria-label="Seat name" value={name} onChange={(event) => setName(event.target.value)} maxLength={100} required />
            <button className="button button-secondary button-small">Save</button>
          </form>
        ) : <div><strong>{seat.name}</strong><small>{seat.assigned_user || "Unassigned"}</small></div>}
        <div className="managed-actions">
          <button className="text-button" onClick={() => setEditing((current) => !current)}>{editing ? "Cancel" : "Rename"}</button>
          <button className="text-button text-danger" onClick={removeSeat}>Delete</button>
        </div>
      </div>
    </div>
  );
}
