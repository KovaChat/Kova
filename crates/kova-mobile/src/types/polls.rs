use super::*;

record! {
    out Poll {
        question: String,
        answers: Vec<PollAnswer>,
        voters: u32,
        ended: bool,
        disclosed: bool,
        max_choices: u32,
    }
}

record! {
    out PollAnswer {
        id: String,
        text: String,
        votes: u32,
        mine: bool,
    }
}

choice! {
    in PollCommand {
        Create { question: String, answers: Vec<String>, max_choices: u32, hidden_until_end: bool },
        Vote { id: MessageId, answers: Vec<String> },
        Edit { id: MessageId, question: String, answers: Vec<String> },
        End(value: MessageId),
    }
}
