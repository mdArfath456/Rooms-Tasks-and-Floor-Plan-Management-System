import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { api } from "../api.js";
import LoadingState from "../components/LoadingState.jsx";
import "./RoomflowPages.css";

export default function NotificationsPage() {
  const [items, setItems] = useState([]);
  const [loading, setLoading] = useState(true);
  const navigate = useNavigate();
  useEffect(() => {
    api("GET","/notifications").then(setItems).finally(()=>setLoading(false));
  }, []);
  async function markAll() {
    await api("POST","/notifications/read");
    setItems((current)=>current.map((item)=>[...item.slice(0,4),1,item[5]]));
  }
  if (loading) return <LoadingState label="Loading notifications..." />;
  return (
    <div className="page-stack">
      <div className="page-heading"><div><p className="eyebrow">SYSTEM</p><h1>Notifications</h1><p className="page-subtitle">Personal updates and workspace alerts.</p></div><button className="button" type="button" onClick={markAll}>Mark all as read</button></div>
      <section className="panel notification-list">
        {items.length === 0 ? <div className="empty-state"><strong>You’re all caught up</strong><p>New workspace notifications will appear here.</p></div> : items.map((item)=>(
          <button type="button" className={item[4] ? "notification-row" : "notification-row notification-unread"} key={item[0]} onClick={()=>item[3] && navigate(item[3])}>
            <span className="notification-dot" /><div><strong>{item[1]}</strong><p>{item[2]}</p><small>{item[5]}</small></div>
          </button>
        ))}
      </section>
    </div>
  );
}
