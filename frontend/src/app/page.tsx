import { redirect } from "next/navigation";

// Personal tool: no landing page, straight into the app.
export default function Home() {
  redirect("/app");
}
