import { useEffect, useState } from "react";
import { api } from "../api.js";
import LoadingState from "../components/LoadingState.jsx";
import "./RoomflowPages.css";

export default function TeamsPage() {
  const [teams, setTeams] = useState([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [form, setForm] = useState({ name:"", description:"" });

  async function load() {
    setLoading(true);
    try { setTeams(await api("GET", "/teams")); setError(""); }
    catch (requestError) { setError(requestError.message); }
    finally { setLoading(false); }
  }
  useEffect(() => { load(); }, []);

  async function create(event) {
    event.preventDefault();
    try {
      await api("POST", "/teams", form);
      setForm({name:"",description:""});
      setNotice("Team created.");
      await load();
    } catch (requestError) { setError(requestError.message); }
  }

  async function remove(team) {
    if (!window.confirm(`Delete ${team[1]}?`)) return;
    try { await api("DELETE", `/teams/${team[0]}`); setNotice("Team deleted."); await load(); }
    catch (requestError) { setError(requestError.message); }
  }

  if (loading) return <LoadingState label="Loading teams..." />;
  return (
    <div className="page-stack">
      <div className="page-heading"><div><p className="eyebrow">PEOPLE</p><h1>Teams</h1><p className="page-subtitle">Create focused groups and protect employee relationships.</p></div></div>
      {error && <div className="alert alert-error">{error}</div>}
      {notice && <div className="alert alert-success">{notice}</div>}
      <section className="roomflow-two-column">
        <form className="panel team-create" onSubmit={create}>
          <div className="panel-heading"><div><h2>Create team</h2><p>Add an operational team</p></div></div>
          <label>Team name<input required value={form.name} onChange={(e)=>setForm({...form,name:e.target.value})} /></label>
          <label>Description<textarea value={form.description} onChange={(e)=>setForm({...form,description:e.target.value})} /></label>
          <button className="button button-primary" type="submit">Create team</button>
        </form>
        <section className="panel">
          <div className="panel-heading"><div><h2>Team directory</h2><p>{teams.length} teams</p></div></div>
          {teams.length === 0 ? <div className="empty-state"><strong>No teams yet</strong><p>Create the first team to begin organizing employees.</p></div> :
            <div className="team-list">{teams.map((team)=>(
              <article key={team[0]}><div className="team-avatar">{team[1].slice(0,2).toUpperCase()}</div><div><strong>{team[1]}</strong><small>{team[2] || "No description"}</small></div><button type="button" className="button button-danger-quiet" onClick={()=>remove(team)}>Delete</button></article>
            ))}</div>}
        </section>
      </section>
    </div>
  );
}
