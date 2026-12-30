// The texts of the application.
import { defineMessages } from "rt:i18n";

export const texts = defineMessages(
  {
    title: "Tasks and talk",
    nav: {
      tasks: "Tasks",
      chat: "Chat",
      signIn: "Sign in",
      signUp: "Sign up",
      signOut: "Sign out",
    },
    home: {
      lead: "A list of what you have to do, and a room to talk about it.",
      picture: "A list with two things done, and two messages",
    },
    account: {
      name: "Name",
      email: "Email",
      password: "Password",
      taken: "There is an account with this address",
      wrong: "The address or the password is wrong",
    },
    tasks: {
      count: "{count, plural, =0 {Nothing to do} one {# task} other {# tasks}}",
      title: "What to do",
      add: "Add",
      done: "Done",
      save: "Save",
      remove: "Delete",
      edit: "Change the task",
    },
    chat: { body: "Your message", send: "Send" },
    mail: { subject: "Your account is ready", text: "Hello, {name}. You can sign in now." },
  },
  {
    es: {
      title: "Tareas y charla",
      nav: {
        tasks: "Tareas",
        chat: "Charla",
        signIn: "Entrar",
        signUp: "Crear cuenta",
        signOut: "Salir",
      },
      home: {
        lead: "Una lista de lo que tienes que hacer y una sala para hablar de ello.",
        picture: "Una lista con dos cosas hechas y dos mensajes",
      },
      account: {
        name: "Nombre",
        email: "Correo",
        password: "Contraseña",
        taken: "Ya hay una cuenta con este correo",
        wrong: "El correo o la contraseña no son correctos",
      },
      tasks: {
        count: "{count, plural, =0 {Nada que hacer} one {# tarea} other {# tareas}}",
        title: "Qué hay que hacer",
        add: "Añadir",
        done: "Hecha",
        save: "Guardar",
        remove: "Borrar",
        edit: "Cambiar la tarea",
      },
      chat: { body: "Tu mensaje", send: "Enviar" },
      mail: { subject: "Tu cuenta está lista", text: "Hola, {name}. Ya puedes entrar." },
    },
  },
);
