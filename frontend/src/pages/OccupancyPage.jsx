import { useEffect, useState } from "react";
import { api } from "../api.js";
import LoadingState from "../components/LoadingState.jsx";
import "./RoomflowPages.css";

export default function OccupancyPage() {
  const [data, setData] = useState(null);
  const [analytics, setAnalytics] = useState(null);
  const [error, setError] = useState("");

  useEffect(() => {
    Promise.all([api("GET", "/occupancy"), api("GET", "/analytics")])
      .then(([occupancy, stats]) => { setData(occupancy); setAnalytics(stats); })
      .catch((requestError) => setError(requestError.message));
  }, []);

  if (!data) return <LoadingState label="Loading occupancy intelligence..." />;
  return (
    <div className="page-stack">
      <div className="page-heading"><div><p className="eyebrow">WORKSPACE INTELLIGENCE</p><h1>Occupancy</h1><p className="page-subtitle">Live utilization based on current SQLite assignments.</p></div></div>
      {error && <div className="alert alert-error">{error}</div>}
      <section className="stat-grid roomflow-stat-grid">
        <article className="stat-card"><p>Total seats</p><strong>{data.total_seats}</strong><small>Across {data.total_rooms} rooms</small></article>
        <article className="stat-card"><p>Occupied</p><strong>{data.occupied_seats}</strong><small>{data.occupancy_percentage}% utilization</small></article>
        <article className="stat-card"><p>Available</p><strong>{data.available_seats}</strong><small>Seats ready for assignment</small></article>
        <article className="stat-card"><p>Active tasks</p><strong>{analytics?.tasks.in_progress || 0}</strong><small>{analytics?.tasks.overdue || 0} overdue</small></article>
      </section>
      <section className="panel">
        <div className="panel-heading"><div><h2>Room utilization</h2><p>Seat occupancy by room</p></div></div>
        <div className="room-utilization-list">
          {data.rooms.map((room) => (
            <article key={room.id}>
              <div><strong>{room.name}</strong><small>{room.occupied_seats} occupied · {room.available_seats} available</small></div>
              <div className="occupancy-track"><span style={{width:`${room.occupancy_percentage}%`}} /></div>
              <b>{room.occupancy_percentage}%</b>
            </article>
          ))}
        </div>
      </section>
    </div>
  );
}
