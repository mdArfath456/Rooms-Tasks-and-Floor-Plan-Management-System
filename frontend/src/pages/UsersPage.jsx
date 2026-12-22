import { useEffect, useMemo, useState } from "react";
import { useOutletContext } from "react-router-dom";
import { api } from "../api.js";
import LoadingState from "../components/LoadingState.jsx";
import { EmptyMessage } from "./Dashboard.jsx";
import { getErrorMessage } from "../utils.js";
import "./UsersPage.css";

export default function UsersPage() {
  const { rooms, version, refresh } = useOutletContext();
  const [users, setUsers] = useState([]);
  const [seats, setSeats] = useState([]);
  const [selectedSeats, setSelectedSeats] = useState({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    let active = true;
    setLoading(true);
    Promise.all([
      api("GET", "/users"),
      Promise.all(rooms.map((room) => api("GET", `/rooms/${room.id}/floor-plan`))),
    ])
      .then(([userList, plans]) => {
        if (!active) return;
        const seatOptions = plans.flatMap((plan) => plan.tables.flatMap((table) => table.seats.map((seat) => ({
          id: seat.id,
          name: `${plan.room_name} · ${table.name} · ${seat.name}`,
          assigned_user: seat.assigned_user,
        }))));
        setUsers(userList);
        setSeats(seatOptions);
        setSelectedSeats(Object.fromEntries(userList.map((item) => [item.id, item.assigned_seat_id || ""])));
        setError("");
      })
      .catch((requestError) => { if (active) setError(getErrorMessage(requestError)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [rooms, version]);

  const regularUsers = useMemo(() => users.filter((item) => item.role === "user"), [users]);

  async function assign(user) {
    const seatId = selectedSeats[user.id];
    if (!seatId) {
      setError("Choose a seat before assigning this user. The API does not provide an unassign action.");
      return;
    }
    try {
      await api("POST", `/seats/${seatId}/assign-user`, { user_id: user.id });
      setNotice(`${user.username} assigned to ${seats.find((seat) => seat.id === seatId)?.name || "the selected seat"}.`);
      setError("");
      refresh();
    } catch (requestError) {
      setError(getErrorMessage(requestError));
      setNotice("");
    }
  }

  return (
    <div className="page-stack">
      <div className="page-heading">
        <div><p className="eyebrow">PEOPLE & ACCESS</p><h1>User management</h1><p className="page-subtitle">Assign regular users to seats. The backend enforces access to rooms and tasks.</p></div>
        <span className="user-total">{regularUsers.length} {regularUsers.length === 1 ? "team member" : "team members"}</span>
      </div>
      {error && <div className="alert alert-error" role="alert">{error}</div>}
      {notice && <div className="alert alert-success" role="status">{notice}</div>}
      <div className="alert alert-info"><strong>Account provisioning</strong><span>User accounts are managed outside this API. This screen only lists existing accounts and assigns their seats.</span></div>
      <section className="panel users-panel">
        <div className="panel-heading"><div><h2>Team members</h2><p>Choose an available seat for each user.</p></div></div>
        {loading ? <LoadingState label="Loading team and seat assignments..." /> : regularUsers.length === 0 ? (
          <EmptyMessage title="No team members found" detail="No regular user accounts were returned by the backend." />
        ) : (
          <div className="user-list">
            {regularUsers.map((user) => {
              const currentSeat = seats.find((seat) => seat.id === user.assigned_seat_id);
              return (
                <article className="user-row" key={user.id}>
                  <div className="user-row-person"><span className="user-avatar">{user.username.slice(0, 1).toUpperCase()}</span><div><strong>{user.username}</strong><small>{currentSeat ? currentSeat.name : "No seat assigned"}</small></div></div>
                  <form className="user-assignment-form" onSubmit={(event) => { event.preventDefault(); assign(user); }}>
                    <label className="sr-only" htmlFor={`seat-${user.id}`}>Assign seat to {user.username}</label>
                    <select id={`seat-${user.id}`} value={selectedSeats[user.id] || ""} onChange={(event) => setSelectedSeats((current) => ({ ...current, [user.id]: event.target.value }))}>
                      <option value="">Choose a seat</option>
                      {seats.map((seat) => <option key={seat.id} value={seat.id}>{seat.name}{seat.assigned_user && seat.assigned_user !== user.username ? ` · assigned to ${seat.assigned_user}` : ""}</option>)}
                    </select>
                    <button className="button button-secondary" disabled={!selectedSeats[user.id] || selectedSeats[user.id] === user.assigned_seat_id}>Save assignment</button>
                  </form>
                </article>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
